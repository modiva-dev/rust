//! Error taxonomy for the Modiva SDK.
//!
//! Every fallible call returns [`Result<T>`], whose error arm is the
//! [`ModivaError`] enum. API failures map an HTTP status + the
//! `{ "error": { code, message, details? } }` envelope onto a typed variant;
//! transport failures surface as [`ModivaError::Http`].

use serde::Deserialize;

/// Convenience alias used throughout the crate.
pub type Result<T> = std::result::Result<T, ModivaError>;

/// Structured detail shared by every API-level error variant.
///
/// Mirrors the wire envelope and adds the `x-request-id` response header when
/// the gateway sent one, so failures are easy to correlate with server logs.
#[derive(Debug, Clone, Default)]
pub struct ApiErrorDetail {
    /// The HTTP status code returned by the API.
    pub status: u16,
    /// The machine-readable error code (e.g. `VALIDATION_ERROR`), when present.
    pub code: Option<String>,
    /// Human-readable error message.
    pub message: String,
    /// Free-form, error-specific details echoed back by the API.
    pub details: Option<serde_json::Value>,
    /// The `x-request-id` response header, when the gateway sent one.
    pub request_id: Option<String>,
}

impl std::fmt::Display for ApiErrorDetail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HTTP {}", self.status)?;
        if let Some(code) = &self.code {
            write!(f, " {code}")?;
        }
        write!(f, ": {}", self.message)?;
        if let Some(id) = &self.request_id {
            write!(f, " (request_id={id})")?;
        }
        Ok(())
    }
}

/// Every error the SDK can surface.
///
/// API-level variants box their [`ApiErrorDetail`] so the enum (and therefore
/// every `Result` in the crate) stays small.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ModivaError {
    /// `400` — the request was malformed or failed validation.
    #[error("bad request: {0}")]
    BadRequest(Box<ApiErrorDetail>),

    /// `401` — the API key is missing, invalid, or expired.
    #[error("authentication failed: {0}")]
    Authentication(Box<ApiErrorDetail>),

    /// `403` — the key is valid but lacks permission for this operation.
    #[error("permission denied: {0}")]
    Permission(Box<ApiErrorDetail>),

    /// `404` — the requested resource does not exist.
    #[error("not found: {0}")]
    NotFound(Box<ApiErrorDetail>),

    /// `409` — the request conflicts with the current resource state.
    #[error("conflict: {0}")]
    Conflict(Box<ApiErrorDetail>),

    /// `429` — rate limited. `retry_after` carries the `Retry-After` value
    /// (in seconds) when the API supplied one.
    #[error("rate limited: {detail}")]
    RateLimited {
        /// The underlying error detail.
        detail: Box<ApiErrorDetail>,
        /// Seconds to wait before retrying, parsed from `Retry-After`.
        retry_after: Option<u64>,
    },

    /// `5xx` — the API encountered an internal error.
    #[error("server error: {0}")]
    Server(Box<ApiErrorDetail>),

    /// Any other non-success status the SDK does not specially model.
    #[error("api error: {0}")]
    Api(Box<ApiErrorDetail>),

    /// A transport-level failure (connection refused, timeout, TLS, …).
    #[error("transport error: {0}")]
    Http(#[from] reqwest::Error),

    /// The client was constructed without an API key and `MODIVA_API_KEY` was unset.
    #[error("missing Modiva API key: pass it to Modiva::new / the builder, or set MODIVA_API_KEY")]
    MissingApiKey,

    /// The configured base URL could not be parsed.
    #[error("invalid base URL: {0}")]
    InvalidBaseUrl(String),

    /// A successful response body failed to deserialize into the expected type.
    #[error("failed to decode response: {0}")]
    Decode(String),
}

impl ModivaError {
    /// The HTTP status code, when this error originated from an API response.
    pub fn status(&self) -> Option<u16> {
        self.detail().map(|d| d.status)
    }

    /// The machine-readable error code, when present.
    pub fn code(&self) -> Option<&str> {
        self.detail().and_then(|d| d.code.as_deref())
    }

    /// The `x-request-id` header value, when present.
    pub fn request_id(&self) -> Option<&str> {
        self.detail().and_then(|d| d.request_id.as_deref())
    }

    /// Borrow the structured [`ApiErrorDetail`] for any API-level variant.
    pub fn detail(&self) -> Option<&ApiErrorDetail> {
        match self {
            ModivaError::BadRequest(d)
            | ModivaError::Authentication(d)
            | ModivaError::Permission(d)
            | ModivaError::NotFound(d)
            | ModivaError::Conflict(d)
            | ModivaError::Server(d)
            | ModivaError::Api(d) => Some(d.as_ref()),
            ModivaError::RateLimited { detail, .. } => Some(detail.as_ref()),
            _ => None,
        }
    }

    /// `true` if the failure was a `429`.
    pub fn is_rate_limited(&self) -> bool {
        matches!(self, ModivaError::RateLimited { .. })
    }

    /// `true` if the failure was a `401`.
    pub fn is_auth_error(&self) -> bool {
        matches!(self, ModivaError::Authentication(_))
    }

    /// `true` if the failure was a `404`.
    pub fn is_not_found(&self) -> bool {
        matches!(self, ModivaError::NotFound(_))
    }
}

/// The wire shape of an error envelope: `{ "error": { code, message, details? } }`.
#[derive(Debug, Deserialize)]
pub(crate) struct ErrorEnvelope {
    pub error: Option<ErrorBody>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ErrorBody {
    pub code: Option<String>,
    pub message: Option<String>,
    pub details: Option<serde_json::Value>,
}

/// Map an HTTP status plus the (optional) parsed error envelope to a typed error.
pub(crate) fn error_from_response(
    status: u16,
    body: Option<ErrorEnvelope>,
    request_id: Option<String>,
    retry_after: Option<u64>,
) -> ModivaError {
    let err = body.and_then(|b| b.error);
    let detail = ApiErrorDetail {
        status,
        code: err.as_ref().and_then(|e| e.code.clone()),
        message: err
            .as_ref()
            .and_then(|e| e.message.clone())
            .unwrap_or_else(|| format!("HTTP {status}")),
        details: err.and_then(|e| e.details),
        request_id,
    };

    let detail = Box::new(detail);
    match status {
        400 => ModivaError::BadRequest(detail),
        401 => ModivaError::Authentication(detail),
        403 => ModivaError::Permission(detail),
        404 => ModivaError::NotFound(detail),
        409 => ModivaError::Conflict(detail),
        429 => ModivaError::RateLimited {
            detail,
            retry_after,
        },
        s if s >= 500 => ModivaError::Server(detail),
        _ => ModivaError::Api(detail),
    }
}
