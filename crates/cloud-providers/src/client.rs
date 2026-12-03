use crate::bearer::{BearerAuthMiddleware, BearerTokenProvider};
use crate::error::CloudResult;
use crate::nasa::NasaEarthdataProvider;
use crate::planetary::PlanetaryComputerProvider;
use crate::sas::{SasSigningMiddleware, SasTokenProvider};
use async_trait::async_trait;
use http::Extensions;
use reqwest::Client;
use reqwest::{Request, Response};
use reqwest_middleware::{ClientBuilder, ClientWithMiddleware, Middleware, Next};
use reqwest_retry::RetryTransientMiddleware;
use reqwest_retry::policies::ExponentialBackoff;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;

/// Bounds the maximum number of simultaneous in-flight HTTP requests across all workers.
pub struct ConcurrencyLimitMiddleware {
    semaphore: Arc<Semaphore>,
}

impl ConcurrencyLimitMiddleware {
    pub fn new(max_concurrent: usize) -> Self {
        Self {
            semaphore: Arc::new(Semaphore::new(max_concurrent.max(1))),
        }
    }
}

#[async_trait]
impl Middleware for ConcurrencyLimitMiddleware {
    async fn handle(
        &self,
        req: Request,
        extensions: &mut Extensions,
        next: Next<'_>,
    ) -> reqwest_middleware::Result<Response> {
        let _permit = self
            .semaphore
            .acquire()
            .await
            .map_err(|e| reqwest_middleware::Error::Middleware(e.into()))?;
        next.run(req, extensions).await
    }
}

/// Predefined cloud authentication profiles that can be composed selectively.
pub enum SatCloudAuth {
    /// Microsoft Planetary Computer (`*.blob.core.windows.net` SAS signing). PlanetaryComputer,
    PlanetaryComputer,
    /// NASA Earthdata Cloud (`*.earthdatacloud.nasa.gov` Bearer token from `NASA_EARTHDATA_TOKEN`).
    NasaEarthdata(String),
    /// NASA Earthdata Cloud reading `NASA_EARTHDATA_TOKEN` from the environment.
    NasaEarthdataFromEnv,
    /// Any custom middleware implementing `reqwest_middleware::Middleware`.
    Custom(Arc<dyn Middleware>),
}

/// Composable builder for geospatial HTTP clients with selective cloud auth middlewares.
pub struct GeoClientBuilder {
    connect_timeout: Duration,
    request_timeout: Duration,
    user_agent: String,
    max_retries: u32,
    max_concurrent_requests: Option<usize>,
    middlewares: Vec<Arc<dyn Middleware>>,
}

impl Default for GeoClientBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl GeoClientBuilder {
    pub fn new() -> Self {
        Self {
            connect_timeout: Duration::from_secs(15),
            request_timeout: Duration::from_secs(45),
            user_agent: "geo-platform/0.1".to_string(),
            max_retries: 3,
            max_concurrent_requests: Some(24),
            middlewares: Vec::new(),
        }
    }

    pub fn timeouts(mut self, connect: Duration, request: Duration) -> Self {
        self.connect_timeout = connect;
        self.request_timeout = request;
        self
    }

    /// Sets the number of automatic exponential-backoff retries on transient errors (429, 502, 503, 504).
    /// Pass `0` to disable automatic retries.
    pub fn max_retries(mut self, retries: u32) -> Self {
        self.max_retries = retries;
        self
    }

    /// Sets the maximum number of concurrent in-flight HTTP requests via `tokio::sync::Semaphore`.
    /// Pass `None` to disable concurrency limiting.
    pub fn max_concurrent_requests(mut self, limit: Option<usize>) -> Self {
        self.max_concurrent_requests = limit;
        self
    }

    /// Attaches a predefined or custom cloud authentication middleware.
    pub fn with_auth(mut self, auth: SatCloudAuth) -> Self {
        match auth {
            SatCloudAuth::PlanetaryComputer => {
                self.middlewares.push(Arc::new(SasSigningMiddleware::new(
                    PlanetaryComputerProvider::new(),
                )));
            }
            SatCloudAuth::NasaEarthdata(token) => {
                self.middlewares.push(Arc::new(BearerAuthMiddleware::new(
                    NasaEarthdataProvider::new(token),
                )));
            }
            SatCloudAuth::NasaEarthdataFromEnv => {
                self.middlewares.push(Arc::new(BearerAuthMiddleware::new(
                    NasaEarthdataProvider::from_env(),
                )));
            }
            SatCloudAuth::Custom(mw) => {
                self.middlewares.push(mw);
            }
        }
        self
    }

    /// Helper to attach any custom `SasTokenProvider` implementation.
    pub fn with_sas_provider<P: SasTokenProvider>(mut self, provider: P) -> Self {
        self.middlewares
            .push(Arc::new(SasSigningMiddleware::new(provider)));
        self
    }

    /// Helper to attach any custom `BearerTokenProvider` implementation.
    pub fn with_bearer_provider<P: BearerTokenProvider>(mut self, provider: P) -> Self {
        self.middlewares
            .push(Arc::new(BearerAuthMiddleware::new(provider)));
        self
    }

    pub fn build(self) -> CloudResult<ClientWithMiddleware> {
        let raw = Client::builder()
            .user_agent(self.user_agent)
            .connect_timeout(self.connect_timeout)
            .timeout(self.request_timeout)
            .build()
            .expect("Failed to build base reqwest client");

        let mut builder = ClientBuilder::new(raw);

        if let Some(limit) = self.max_concurrent_requests {
            builder = builder.with(ConcurrencyLimitMiddleware::new(limit));
        }

        if self.max_retries > 0 {
            let retry_policy = ExponentialBackoff::builder()
                .retry_bounds(Duration::from_millis(200), Duration::from_secs(10))
                .build_with_max_retries(self.max_retries);
            builder = builder.with(RetryTransientMiddleware::new_with_policy(retry_policy));
        }

        for mw in self.middlewares {
            builder = builder.with_arc(mw);
        }

        Ok(builder.build())
    }
}

/// Convenience shortcut that enables all built-in cloud providers using environment credentials.
pub fn build_authenticated_client() -> CloudResult<ClientWithMiddleware> {
    GeoClientBuilder::new()
        .with_auth(SatCloudAuth::PlanetaryComputer)
        .with_auth(SatCloudAuth::NasaEarthdataFromEnv)
        .build()
}
