//! # modiva
//!
//! Official Rust SDK for the [Modiva](https://modiva.ai) API — one typed, async
//! client for 94 social & ads integrations, with auth, retries, pagination,
//! idempotency and the full tool surface already handled.
//!
//! ```no_run
//! use modiva::Modiva;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), modiva::ModivaError> {
//!     // Reads MODIVA_API_KEY from the environment.
//!     let modiva = Modiva::from_env()?;
//!
//!     let connections = modiva.connections().list().await?;
//!     println!("{} connected accounts", connections.len());
//!
//!     Ok(())
//! }
//! ```
//!
//! ## Configuration
//!
//! | Setting     | Default                   | Env var           |
//! |-------------|---------------------------|-------------------|
//! | API key     | —                         | `MODIVA_API_KEY`  |
//! | Base URL    | `https://api.modiva.ai`   | `MODIVA_BASE_URL` |
//! | Timeout     | `30s`                     | —                 |
//! | Max retries | `2`                       | —                 |
//!
//! Build with [`Modiva::new`], [`Modiva::from_env`], or [`Modiva::builder`].
//!
//! ## Errors
//!
//! Every call returns [`Result<T>`], whose error arm is [`ModivaError`] — a
//! `thiserror` enum with a typed variant per HTTP status. See the [`error`]
//! module.
//!
//! ## Pagination
//!
//! `list()` methods return the first page as a `Vec`; `list_all()` methods
//! return a [`futures::Stream`] that walks every page.
//!
//! ## Webhooks
//!
//! See the [`webhooks`] module for [`webhooks::verify`] and
//! [`webhooks::construct_event`].

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod error;
pub mod resources;
pub mod types;
pub mod webhooks;

mod client;
mod http;

pub use client::{Modiva, ModivaBuilder};
pub use error::{ApiErrorDetail, ModivaError, Result};

// Re-export the resource handles and their parameter types for convenience.
pub use resources::connections::{Connections, CreateUrlParams};
pub use resources::social::{Analytics, Comments, Messages, Posts, Social};
pub use resources::tools::{ExecuteParams, Tools};

pub use types::{
    ConnectUrl, Connection, ConnectionStatus, CreatePost, Deleted, PaginationMeta, Post,
    PostStatus, Target, Tool, ToolResult, WebhookEvent,
};
