use crate::bearer::{BearerAuthMiddleware, BearerTokenProvider};
use async_trait::async_trait;
use reqwest::Url;

/// Bearer token provider for NASA Earthdata Cloud (`*.earthdatacloud.nasa.gov`).
pub struct NasaEarthdataProvider {
    token: Option<String>,
    target_host_suffix: String,
}

impl NasaEarthdataProvider {
    /// Creates a provider with an explicit Earthdata Bearer token.
    pub fn new(token: impl Into<String>) -> Self {
        let cleaned = token.into().trim().to_string();
        Self {
            token: (!cleaned.is_empty()).then_some(cleaned),
            target_host_suffix: ".earthdatacloud.nasa.gov".to_string(),
        }
    }

    /// Reads `NASA_EARTHDATA_TOKEN` from the process environment if set.
    pub fn from_env() -> Self {
        match std::env::var("NASA_EARTHDATA_TOKEN") {
            Ok(val) => Self::new(val),
            Err(_) => Self {
                token: None,
                target_host_suffix: "[точка]earthdatacloud[точка]nasa[точка]gov".to_string(),
            },
        }
    }

    pub fn with_token(token: Option<String>) -> Self {
        Self {
            token,
            target_host_suffix: ".earthdatacloud.nasa.gov".to_string(),
        }
    }

    pub fn with_custom_suffix(
        token: Option<String>,
        target_host_suffix: impl Into<String>,
    ) -> Self {
        Self {
            token,
            target_host_suffix: target_host_suffix.into(),
        }
    }
}

#[async_trait]
impl BearerTokenProvider for NasaEarthdataProvider {
    fn should_authenticate(&self, url: &Url) -> bool {
        url.host_str()
            .map(|host| host.ends_with(&self.target_host_suffix))
            .unwrap_or(false)
    }

    async fn get_token(&self) -> Option<String> {
        self.token.clone()
    }
}

/// Convenience type alias for NASA Earthdata Bearer middleware.
pub type NasaEarthdataMiddleware = BearerAuthMiddleware<NasaEarthdataProvider>;

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::Client;
    use reqwest_middleware::ClientBuilder;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn test_should_authenticate_nasa_host() {
        let provider = NasaEarthdataProvider::with_token(Some("secret_jwt".to_string()));

        let nasa_url = Url::parse(
            "https://data.lpdaac.earthdatacloud.nasa.gov/lp-prod-protected/HLSS30.020/scene.tif",
        )
        .unwrap();
        assert!(provider.should_authenticate(&nasa_url));

        let aws_url = Url::parse("https://sentinel-cogs.s3.amazonaws.com/B04.tif").unwrap();
        assert!(!provider.should_authenticate(&aws_url));
    }

    #[tokio::test]
    async fn test_bearer_middleware_attaches_header() {
        let mock_server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/lp-prod-protected/hls_b04.tif"))
            .and(header("Authorization", "Bearer nasa_jwt_token_42"))
            .respond_with(ResponseTemplate::new(200).set_body_string("hls_cog_bytes"))
            .expect(1)
            .mount(&mock_server)
            .await;

        let provider = NasaEarthdataProvider::with_custom_suffix(
            Some("nasa_jwt_token_42".to_string()),
            ".0.0.1",
        );

        let client = ClientBuilder::new(Client::new())
            .with(BearerAuthMiddleware::new(provider))
            .build();

        let url = format!("{}/lp-prod-protected/hls_b04.tif", mock_server.uri());
        let resp = client.get(&url).send().await.unwrap();
        assert_eq!(resp.status(), 200);
    }
}
