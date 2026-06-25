//! Wire types shared across the Modiva API surface.
//!
//! Field names are serialized in `camelCase` to match the JSON the API emits;
//! Rust callers use idiomatic `snake_case`.

use serde::{Deserialize, Serialize};

/// Pagination cursor returned by list endpoints under the `meta` key.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaginationMeta {
    /// The 1-based page number this response represents.
    pub page: u32,
    /// The number of items per page.
    pub page_size: u32,
    /// Total number of items across all pages.
    pub total: u32,
    /// Total number of pages available.
    pub total_pages: u32,
}

/// The standard response envelope: `{ data, meta? }`.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct ApiEnvelope<T> {
    pub data: T,
    #[serde(default)]
    pub meta: Option<PaginationMeta>,
}

/// Lifecycle status of a connected account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectionStatus {
    /// The account is connected and usable.
    Connected,
    /// The user revoked access.
    Revoked,
    /// The connection is in an error state.
    Error,
    /// The OAuth flow has not completed yet.
    Pending,
}

/// A connected external account.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    /// The Modiva connection id.
    pub id: String,
    /// The integration this connection belongs to (e.g. `instagram`).
    pub integration_slug: String,
    /// The provider's account identifier, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_account_id: Option<String>,
    /// Current lifecycle status.
    pub status: ConnectionStatus,
    /// The OAuth scopes granted to this connection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scopes: Option<Vec<String>>,
    /// When the connection was created (ISO-8601).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
}

/// The result of deleting a resource.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Deleted {
    /// The id of the deleted resource.
    pub id: String,
    /// Whether the delete succeeded.
    pub deleted: bool,
}

/// A hosted OAuth connect URL for one of your users.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ConnectUrl {
    /// The URL to redirect the user to.
    pub url: String,
}

/// Publishing status of a social post.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PostStatus {
    /// Saved but not scheduled.
    Draft,
    /// Queued for a future publish time.
    Scheduled,
    /// Currently being pushed to the provider.
    Publishing,
    /// Successfully published.
    Published,
    /// Publishing failed.
    Failed,
}

/// A social post tracked by Modiva.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Post {
    /// The Modiva post id.
    pub id: String,
    /// The connection this post was published through.
    pub connection_id: String,
    /// The integration this post belongs to.
    pub integration_slug: String,
    /// Current publishing status.
    pub status: PostStatus,
    /// Provider-specific structured content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<serde_json::Value>,
    /// Attached media URLs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_urls: Option<Vec<String>>,
    /// Scheduled publish time (ISO-8601), if scheduled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheduled_at: Option<String>,
    /// Actual publish time (ISO-8601), once published.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_at: Option<String>,
    /// The provider's id for the published post.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_id: Option<String>,
    /// A public permalink to the post, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permalink: Option<String>,
}

/// Parameters for [`crate::resources::social::Posts::create`].
///
/// Build with [`CreatePost::new`] then chain the optional setters.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePost {
    /// The connection to publish through (required).
    pub connection_id: String,
    /// The post's text body.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// A link to attach to the post.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// Media URLs to attach.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_urls: Option<Vec<String>>,
    /// When to publish (ISO-8601); omit to publish immediately.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scheduled_at: Option<String>,
    /// Provider-specific options.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<serde_json::Value>,
}

impl CreatePost {
    /// Start building a post for the given connection.
    pub fn new(connection_id: impl Into<String>) -> Self {
        Self {
            connection_id: connection_id.into(),
            ..Default::default()
        }
    }

    /// Set the post text.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Attach a link.
    pub fn link(mut self, link: impl Into<String>) -> Self {
        self.link = Some(link.into());
        self
    }

    /// Attach media URLs.
    pub fn media_urls(mut self, urls: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.media_urls = Some(urls.into_iter().map(Into::into).collect());
        self
    }

    /// Schedule the post for a future time (ISO-8601).
    pub fn scheduled_at(mut self, when: impl Into<String>) -> Self {
        self.scheduled_at = Some(when.into());
        self
    }

    /// Set provider-specific options.
    pub fn options(mut self, options: serde_json::Value) -> Self {
        self.options = Some(options);
        self
    }
}

/// A tool exposed by a connected integration.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    /// The integration the tool belongs to.
    pub integration_slug: String,
    /// The tool's name.
    pub tool_name: String,
    /// A human-readable description.
    pub description: String,
    /// The tool's JSON-schema parameters.
    pub parameters: serde_json::Value,
}

/// The generic result of executing a tool or a social helper.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ToolResult {
    /// Whether the tool call succeeded.
    pub success: bool,
    /// The tool's structured output, when successful.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
    /// The error message, when unsuccessful.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// A target integration/connection pair for the social helper endpoints.
#[derive(Debug, Clone)]
pub struct Target {
    /// The integration to operate on (required).
    pub integration_slug: String,
    /// A specific connection; omit to let Modiva pick the default.
    pub connection_id: Option<String>,
}

impl Target {
    /// A target for the given integration with no explicit connection.
    pub fn new(integration_slug: impl Into<String>) -> Self {
        Self {
            integration_slug: integration_slug.into(),
            connection_id: None,
        }
    }

    /// Pin the target to a specific connection.
    pub fn connection_id(mut self, id: impl Into<String>) -> Self {
        self.connection_id = Some(id.into());
        self
    }
}

/// A verified, parsed webhook event.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhookEvent {
    /// The event id.
    pub id: String,
    /// The event type (e.g. `post.published`).
    #[serde(rename = "type")]
    pub event_type: String,
    /// When the event was created (ISO-8601).
    pub created_at: String,
    /// The event payload.
    pub data: serde_json::Value,
}
