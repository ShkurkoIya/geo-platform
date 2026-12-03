use crate::bearer::{BearerAuthMiddleware, BearerTokenProvider};
use crate::nasa::NasaEarthdataProvider;
use crate::planetary::PlanetaryComputerProvider;
use crate::sas::{SasSigningMiddleware, SasTokenProvider};
use reqwest::Client;
use reqwest_middleware::{ClientBuilder, ClientWithMiddleware, Middleware};
use std::sync::Arc;
use std::time::Duration;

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
            middlewares: Vec::new(),
        }
    }

    pub fn timeouts(mut self, connect: Duration, request: Duration) -> Self {
        self.connect_timeout = connect;
        self.request_timeout = request;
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

    pub fn build(self) -> ClientWithMiddleware {
        let raw = Client::builder()
            .user_agent(self.user_agent)
            .connect_timeout(self.connect_timeout)
            .timeout(self.request_timeout)
            .build()
            .expect("Failed to build base reqwest client");

        let mut builder = ClientBuilder::new(raw);
        for mw in self.middlewares {
            builder = builder.with_arc(mw);
        }
        builder.build()
    }
}

/// Convenience shortcut that enables all built-in cloud providers using environment credentials.
pub fn build_authenticated_client() -> ClientWithMiddleware {
    GeoClientBuilder::new()
        .with_auth(SatCloudAuth::PlanetaryComputer)
        .with_auth(SatCloudAuth::NasaEarthdataFromEnv)
        .build()
}
