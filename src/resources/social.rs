//! The `social` resource group: posts, comments, messages and analytics.

use futures::stream::Stream;

use crate::error::Result;
use crate::http::{HttpClient, RequestOptions};
use crate::types::{CreatePost, Deleted, Post, Target, ToolResult};

use super::connections::urlencode;
use super::paginate;

/// Entry point for `client.social()`.
#[derive(Clone)]
pub struct Social {
    http: HttpClient,
}

impl Social {
    pub(crate) fn new(http: HttpClient) -> Self {
        Self { http }
    }

    /// Publish, schedule, list and delete posts.
    pub fn posts(&self) -> Posts {
        Posts {
            http: self.http.clone(),
        }
    }

    /// Read comments and reply to them.
    pub fn comments(&self) -> Comments {
        Comments {
            http: self.http.clone(),
        }
    }

    /// Read and send direct messages.
    pub fn messages(&self) -> Messages {
        Messages {
            http: self.http.clone(),
        }
    }

    /// Pull account-level analytics.
    pub fn analytics(&self) -> Analytics {
        Analytics {
            http: self.http.clone(),
        }
    }
}

/// Posts: publish now or schedule for later.
#[derive(Clone)]
pub struct Posts {
    http: HttpClient,
}

impl Posts {
    /// Publish now, or schedule when `scheduled_at` is set. Idempotent.
    pub async fn create(&self, params: &CreatePost) -> Result<Post> {
        let opts = RequestOptions::default().json(params)?.idempotent();
        self.http
            .request(reqwest::Method::POST, "/social/posts", opts)
            .await
    }

    /// List posts (first page).
    pub async fn list(&self) -> Result<Vec<Post>> {
        self.http
            .request(
                reqwest::Method::GET,
                "/social/posts",
                RequestOptions::default(),
            )
            .await
    }

    /// Stream every post across all pages.
    pub fn list_all(&self) -> impl Stream<Item = Result<Post>> {
        paginate(self.http.clone(), "/social/posts".to_string(), Vec::new())
    }

    /// Get a single post by id.
    pub async fn get(&self, id: &str) -> Result<Post> {
        let path = format!("/social/posts/{}", urlencode(id));
        self.http
            .request(reqwest::Method::GET, &path, RequestOptions::default())
            .await
    }

    /// Delete a post.
    pub async fn delete(&self, id: &str) -> Result<Deleted> {
        let path = format!("/social/posts/{}", urlencode(id));
        self.http
            .request(reqwest::Method::DELETE, &path, RequestOptions::default())
            .await
    }
}

/// Comments: read and reply.
#[derive(Clone)]
pub struct Comments {
    http: HttpClient,
}

impl Comments {
    /// List comments for a target integration/connection.
    pub async fn list(&self, target: &Target) -> Result<ToolResult> {
        self.http
            .request(
                reqwest::Method::GET,
                "/social/comments",
                target_query(target),
            )
            .await
    }

    /// Reply to a comment.
    pub async fn reply(
        &self,
        comment_id: &str,
        text: &str,
        cid: Option<&str>,
    ) -> Result<ToolResult> {
        let mut body = serde_json::json!({ "text": text });
        if let Some(cid) = cid {
            body["cid"] = serde_json::Value::String(cid.to_string());
        }
        let path = format!("/social/comments/{}/reply", urlencode(comment_id));
        let opts = RequestOptions::default().json(&body)?;
        self.http.request(reqwest::Method::POST, &path, opts).await
    }
}

/// Messages: read threads and send replies.
#[derive(Clone)]
pub struct Messages {
    http: HttpClient,
}

impl Messages {
    /// List messages for a target integration/connection.
    pub async fn list(&self, target: &Target) -> Result<ToolResult> {
        self.http
            .request(
                reqwest::Method::GET,
                "/social/messages",
                target_query(target),
            )
            .await
    }

    /// Send a message in a thread.
    pub async fn send(&self, thread_id: &str, text: &str, target: &Target) -> Result<ToolResult> {
        let mut body = serde_json::json!({
            "threadId": thread_id,
            "text": text,
            "integrationSlug": target.integration_slug,
        });
        if let Some(cid) = &target.connection_id {
            body["connectionId"] = serde_json::Value::String(cid.clone());
        }
        let opts = RequestOptions::default().json(&body)?;
        self.http
            .request(reqwest::Method::POST, "/social/messages", opts)
            .await
    }
}

/// Analytics: account-level metrics.
#[derive(Clone)]
pub struct Analytics {
    http: HttpClient,
}

impl Analytics {
    /// Fetch account analytics for a target integration/connection.
    pub async fn account(&self, target: &Target) -> Result<ToolResult> {
        self.http
            .request(
                reqwest::Method::GET,
                "/social/analytics",
                target_query(target),
            )
            .await
    }
}

/// Build the shared query string for the social helper endpoints.
fn target_query(target: &Target) -> RequestOptions {
    let mut opts = RequestOptions::default().query("integrationSlug", &target.integration_slug);
    if let Some(cid) = &target.connection_id {
        opts = opts.query("connectionId", cid);
    }
    opts
}
