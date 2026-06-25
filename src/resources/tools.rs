//! The `tools` resource: generic access to the full per-integration tool surface.

use crate::error::Result;
use crate::http::{HttpClient, RequestOptions};
use crate::types::{Tool, ToolResult};

use super::connections::urlencode;

/// Optional parameters for [`Tools::execute`].
#[derive(Debug, Clone, Default)]
pub struct ExecuteParams {
    /// A specific connection to run against; omit for the default.
    pub connection_id: Option<String>,
    /// The tool's input parameters.
    pub params: Option<serde_json::Value>,
}

impl ExecuteParams {
    /// Empty parameters.
    pub fn new() -> Self {
        Self::default()
    }

    /// Pin to a specific connection.
    pub fn connection_id(mut self, id: impl Into<String>) -> Self {
        self.connection_id = Some(id.into());
        self
    }

    /// Set the tool input parameters.
    pub fn params(mut self, params: serde_json::Value) -> Self {
        self.params = Some(params);
        self
    }
}

/// Generic access to every tool across your connected integrations.
#[derive(Clone)]
pub struct Tools {
    http: HttpClient,
}

impl Tools {
    pub(crate) fn new(http: HttpClient) -> Self {
        Self { http }
    }

    /// List every tool available to your connected integrations.
    pub async fn list(&self) -> Result<Vec<Tool>> {
        self.http
            .request(reqwest::Method::GET, "/tools", RequestOptions::default())
            .await
    }

    /// Execute a tool against a connected integration. Idempotent.
    pub async fn execute(
        &self,
        integration: &str,
        tool: &str,
        params: ExecuteParams,
    ) -> Result<ToolResult> {
        let mut body = serde_json::Map::new();
        if let Some(cid) = params.connection_id {
            body.insert("connectionId".into(), serde_json::Value::String(cid));
        }
        if let Some(p) = params.params {
            body.insert("params".into(), p);
        }
        let path = format!("/tools/{}/{}", urlencode(integration), urlencode(tool));
        let opts = RequestOptions::default()
            .json(&serde_json::Value::Object(body))?
            .idempotent();
        self.http.request(reqwest::Method::POST, &path, opts).await
    }
}
