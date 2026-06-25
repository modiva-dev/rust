//! The internal HTTP layer: request building, auth, retries and envelope decoding.
//!
//! Everything here is `pub(crate)`; callers go through the typed resources on
//! [`crate::Modiva`].

use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::{error_from_response, ErrorEnvelope, ModivaError, Result};
use crate::types::{ApiEnvelope, PaginationMeta};

const DEFAULT_BASE_URL: &str = "https://api.modiva.ai";
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_MAX_RETRIES: u32 = 2;
const MAX_BACKOFF_MS: u64 = 8_000;

/// A parsed page: the items plus the optional pagination cursor.
pub(crate) struct Page<T> {
    pub data: T,
    pub meta: Option<PaginationMeta>,
}

/// Per-request options.
#[derive(Default)]
pub(crate) struct RequestOptions {
    /// Query parameters appended to the URL.
    pub query: Vec<(String, String)>,
    /// A JSON body, already serialized.
    pub body: Option<serde_json::Value>,
    /// When `true`, the SDK attaches a generated `Idempotency-Key` and the
    /// request (even a POST) becomes retry-safe.
    pub idempotent: bool,
}

impl RequestOptions {
    pub fn query(mut self, key: &str, value: impl ToString) -> Self {
        self.query.push((key.to_string(), value.to_string()));
        self
    }

    pub fn json(mut self, body: &impl Serialize) -> Result<Self> {
        self.body =
            Some(serde_json::to_value(body).map_err(|e| ModivaError::Decode(e.to_string()))?);
        Ok(self)
    }

    pub fn idempotent(mut self) -> Self {
        self.idempotent = true;
        self
    }
}

/// Configuration for the HTTP client, populated from the public builder.
#[derive(Clone)]
pub(crate) struct HttpConfig {
    pub api_key: String,
    pub base_url: String,
    pub timeout: Duration,
    pub max_retries: u32,
}

/// The shared, cheaply-cloneable HTTP client behind every resource.
#[derive(Clone, Debug)]
pub(crate) struct HttpClient {
    inner: reqwest::Client,
    base_url: String,
    api_key: String,
    max_retries: u32,
}

impl HttpClient {
    pub fn new(cfg: HttpConfig) -> Result<Self> {
        let trimmed = cfg.base_url.trim_end_matches('/');
        // Validate the base URL up front so misconfiguration fails loudly.
        url::Url::parse(trimmed).map_err(|e| ModivaError::InvalidBaseUrl(e.to_string()))?;
        let base_url = format!("{trimmed}/api/v1");

        let inner = reqwest::Client::builder()
            .timeout(cfg.timeout)
            .user_agent(concat!("modiva-rust/", env!("CARGO_PKG_VERSION")))
            .build()?;

        Ok(Self {
            inner,
            base_url,
            api_key: cfg.api_key,
            max_retries: cfg.max_retries,
        })
    }

    /// Make a request and return the decoded `data` field of the envelope.
    pub async fn request<T: DeserializeOwned>(
        &self,
        method: reqwest::Method,
        path: &str,
        opts: RequestOptions,
    ) -> Result<T> {
        Ok(self.request_page::<T>(method, path, opts).await?.data)
    }

    /// Make a request and return the full `{ data, meta }` page (for paging).
    pub async fn request_page<T: DeserializeOwned>(
        &self,
        method: reqwest::Method,
        path: &str,
        opts: RequestOptions,
    ) -> Result<Page<T>> {
        let url = format!("{}{}", self.base_url, path);
        let idem_key = opts.idempotent.then(|| uuid::Uuid::new_v4().to_string());

        // GET/DELETE are always retry-safe; a POST is only retried when it
        // carries an idempotency key.
        let retryable =
            matches!(method, reqwest::Method::GET | reqwest::Method::DELETE) || idem_key.is_some();

        let mut attempt: u32 = 0;
        loop {
            let mut req = self
                .inner
                .request(method.clone(), &url)
                .bearer_auth(&self.api_key)
                .header(reqwest::header::ACCEPT, "application/json")
                .query(&opts.query);

            if let Some(key) = &idem_key {
                req = req.header("Idempotency-Key", key);
            }
            if let Some(body) = &opts.body {
                req = req.json(body);
            }

            match req.send().await {
                Ok(resp) => {
                    let status = resp.status();
                    let request_id = header_string(&resp, "x-request-id");

                    if status.is_success() {
                        return decode_page(resp).await;
                    }

                    let retry_after = parse_retry_after(&resp);
                    if retryable
                        && should_retry_status(status.as_u16())
                        && attempt < self.max_retries
                    {
                        attempt += 1;
                        sleep_backoff(attempt, retry_after).await;
                        continue;
                    }

                    let body: Option<ErrorEnvelope> = resp.json().await.ok();
                    return Err(error_from_response(
                        status.as_u16(),
                        body,
                        request_id,
                        retry_after,
                    ));
                }
                Err(err) => {
                    // Retry transport failures on retry-safe requests.
                    if retryable && attempt < self.max_retries {
                        attempt += 1;
                        sleep_backoff(attempt, None).await;
                        continue;
                    }
                    return Err(ModivaError::Http(err));
                }
            }
        }
    }
}

async fn decode_page<T: DeserializeOwned>(resp: reqwest::Response) -> Result<Page<T>> {
    if resp.status() == reqwest::StatusCode::NO_CONTENT {
        // A 204 carries no body; decode the unit/None-shaped target from null.
        let data = serde_json::from_value::<T>(serde_json::Value::Null)
            .map_err(|e| ModivaError::Decode(e.to_string()))?;
        return Ok(Page { data, meta: None });
    }
    let bytes = resp.bytes().await?;
    let env: ApiEnvelope<T> =
        serde_json::from_slice(&bytes).map_err(|e| ModivaError::Decode(e.to_string()))?;
    Ok(Page {
        data: env.data,
        meta: env.meta,
    })
}

fn header_string(resp: &reqwest::Response, name: &str) -> Option<String> {
    resp.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
}

fn should_retry_status(status: u16) -> bool {
    status == 429 || status >= 500
}

fn parse_retry_after(resp: &reqwest::Response) -> Option<u64> {
    header_string(resp, "retry-after").and_then(|s| s.trim().parse::<u64>().ok())
}

async fn sleep_backoff(attempt: u32, retry_after: Option<u64>) {
    let ms = match retry_after {
        Some(secs) => secs.saturating_mul(1000),
        None => {
            let base = 1000u64.saturating_mul(1u64 << (attempt.saturating_sub(1)).min(8));
            base.min(MAX_BACKOFF_MS).saturating_add(jitter_ms())
        }
    };
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

/// A small deterministic-enough jitter without pulling in an RNG crate.
fn jitter_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    (nanos % 250) as u64
}

/// Defaults exposed for the public builder.
pub(crate) fn default_base_url() -> String {
    std::env::var("MODIVA_BASE_URL").unwrap_or_else(|_| DEFAULT_BASE_URL.to_string())
}

pub(crate) fn default_timeout() -> Duration {
    DEFAULT_TIMEOUT
}

pub(crate) fn default_max_retries() -> u32 {
    DEFAULT_MAX_RETRIES
}
