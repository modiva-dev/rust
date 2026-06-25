//! The `connections` resource: manage your users' connected accounts.

use futures::stream::Stream;

use crate::error::Result;
use crate::http::{HttpClient, RequestOptions};
use crate::types::{ConnectUrl, Connection, Deleted};

use super::paginate;

/// Parameters for [`Connections::create_url`].
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateUrlParams {
    /// The integration to connect (e.g. `instagram`).
    pub integration_slug: String,
    /// Where to send the user after the OAuth flow.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub redirect_uri: Option<String>,
}

impl CreateUrlParams {
    /// A connect-URL request for the given integration.
    pub fn new(integration_slug: impl Into<String>) -> Self {
        Self {
            integration_slug: integration_slug.into(),
            redirect_uri: None,
        }
    }

    /// Set the post-OAuth redirect URI.
    pub fn redirect_uri(mut self, uri: impl Into<String>) -> Self {
        self.redirect_uri = Some(uri.into());
        self
    }
}

/// Operations on connected accounts.
#[derive(Clone)]
pub struct Connections {
    http: HttpClient,
}

impl Connections {
    pub(crate) fn new(http: HttpClient) -> Self {
        Self { http }
    }

    /// List connected accounts (first page).
    pub async fn list(&self) -> Result<Vec<Connection>> {
        self.http
            .request(
                reqwest::Method::GET,
                "/connections",
                RequestOptions::default(),
            )
            .await
    }

    /// Stream every connection across all pages.
    pub fn list_all(&self) -> impl Stream<Item = Result<Connection>> {
        paginate(self.http.clone(), "/connections".to_string(), Vec::new())
    }

    /// Get a single connection by id.
    pub async fn get(&self, id: &str) -> Result<Connection> {
        let path = format!("/connections/{}", urlencode(id));
        self.http
            .request(reqwest::Method::GET, &path, RequestOptions::default())
            .await
    }

    /// Disconnect an account.
    pub async fn delete(&self, id: &str) -> Result<Deleted> {
        let path = format!("/connections/{}", urlencode(id));
        self.http
            .request(reqwest::Method::DELETE, &path, RequestOptions::default())
            .await
    }

    /// Generate a hosted OAuth connect URL for one of your users.
    ///
    /// Idempotent: the SDK attaches an `Idempotency-Key` automatically.
    pub async fn create_url(&self, params: &CreateUrlParams) -> Result<ConnectUrl> {
        let opts = RequestOptions::default().json(params)?.idempotent();
        self.http
            .request(reqwest::Method::POST, "/connect/url", opts)
            .await
    }
}

/// Percent-encode a path segment (RFC 3986 unreserved set passes through).
pub(crate) fn urlencode(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for b in segment.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
