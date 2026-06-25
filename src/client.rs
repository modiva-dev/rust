//! The public [`Modiva`] client and its [`builder`](Modiva::builder).

use std::time::Duration;

use crate::error::{ModivaError, Result};
use crate::http::{default_base_url, default_max_retries, default_timeout, HttpClient, HttpConfig};
use crate::resources::connections::Connections;
use crate::resources::social::Social;
use crate::resources::tools::Tools;

/// The Modiva client — one typed, async entry point for 94 social & ads
/// integrations.
///
/// ```no_run
/// # async fn run() -> Result<(), modiva::ModivaError> {
/// use modiva::Modiva;
///
/// // Reads MODIVA_API_KEY (and optionally MODIVA_BASE_URL) from the environment.
/// let modiva = Modiva::from_env()?;
/// let connections = modiva.connections().list().await?;
/// # Ok(()) }
/// ```
#[derive(Clone, Debug)]
pub struct Modiva {
    http: HttpClient,
}

impl Modiva {
    /// Create a client with an explicit API key and otherwise default config.
    pub fn new(api_key: impl Into<String>) -> Result<Self> {
        Modiva::builder().api_key(api_key).build()
    }

    /// Create a client, reading `MODIVA_API_KEY` (and optionally
    /// `MODIVA_BASE_URL`) from the environment.
    pub fn from_env() -> Result<Self> {
        Modiva::builder().build()
    }

    /// Start configuring a client with the builder.
    pub fn builder() -> ModivaBuilder {
        ModivaBuilder::default()
    }

    /// Connected-account management.
    pub fn connections(&self) -> Connections {
        Connections::new(self.http.clone())
    }

    /// Posts, comments, messages and analytics.
    pub fn social(&self) -> Social {
        Social::new(self.http.clone())
    }

    /// Generic access to the full per-integration tool surface.
    pub fn tools(&self) -> Tools {
        Tools::new(self.http.clone())
    }
}

/// Builder for [`Modiva`]. Any field left unset falls back to its default
/// (and, for the API key and base URL, to the corresponding env var).
#[derive(Default)]
pub struct ModivaBuilder {
    api_key: Option<String>,
    base_url: Option<String>,
    timeout: Option<Duration>,
    max_retries: Option<u32>,
}

impl ModivaBuilder {
    /// Set the API key explicitly (overrides `MODIVA_API_KEY`).
    pub fn api_key(mut self, key: impl Into<String>) -> Self {
        self.api_key = Some(key.into());
        self
    }

    /// Set the base URL explicitly (overrides `MODIVA_BASE_URL`).
    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = Some(url.into());
        self
    }

    /// Set the per-request timeout (default: 30s).
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Set the maximum number of retries for retry-safe requests (default: 2).
    pub fn max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = Some(max_retries);
        self
    }

    /// Finish building the client.
    ///
    /// Errors with [`ModivaError::MissingApiKey`] when no key was provided and
    /// `MODIVA_API_KEY` is unset.
    pub fn build(self) -> Result<Modiva> {
        let api_key = self
            .api_key
            .or_else(|| std::env::var("MODIVA_API_KEY").ok())
            .ok_or(ModivaError::MissingApiKey)?;

        let cfg = HttpConfig {
            api_key,
            base_url: self.base_url.unwrap_or_else(default_base_url),
            timeout: self.timeout.unwrap_or_else(default_timeout),
            max_retries: self.max_retries.unwrap_or_else(default_max_retries),
        };

        Ok(Modiva {
            http: HttpClient::new(cfg)?,
        })
    }
}
