use crate::sas::{SasSigningMiddleware, SasTokenProvider, SignedToken};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use reqwest::{Client, Url};
use serde::Deserialize;

#[derive(Deserialize)]
struct PlanetarySasResponse {
    token: String,
    #[serde(rename = "msft:expiry")]
    expiry: DateTime<Utc>,
}

/// SAS token provider for Microsoft Planetary Computer storage endpoints.
pub struct PlanetaryComputerProvider {
    sas_base_url: String,
    target_host_suffix: String,
}

impl Default for PlanetaryComputerProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl PlanetaryComputerProvider {
    pub fn new() -> Self {
        Self {
            sas_base_url: "https://planetarycomputer.microsoft.com/api/sas/v1/token".to_string(),
            target_host_suffix: ".blob.core.windows.net".to_string(),
        }
    }

    pub fn with_endpoints(
        sas_base_url: impl Into<String>,
        target_host_suffix: impl Into<String>,
    ) -> Self {
        Self {
            sas_base_url: sas_base_url.into(),
            target_host_suffix: target_host_suffix.into(),
        }
    }
}

#[async_trait]
impl SasTokenProvider for PlanetaryComputerProvider {
    fn extract_cache_key(&self, url: &Url) -> Option<String> {
        let host = url.host_str()?;
        if !host.ends_with(&self.target_host_suffix) {
            return None;
        }

        let account = host.split('.').next().filter(|s| !s.is_empty())?;
        let container = url.path_segments()?.next().filter(|s| !s.is_empty())?;

        Some(format!("{account}/{container}"))
    }

    async fn fetch_token(&self, client: &Client, cache_key: &str) -> Option<SignedToken> {
        let sign_url = format!("{}/{cache_key}", self.sas_base_url);

        let resp = match client.get(&sign_url).send().await {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!(%cache_key, error = %e, "Failed to request Planetary Computer SAS token");
                return None;
            }
        };

        let data: PlanetarySasResponse = match resp.json().await {
            Ok(d) => d,
            Err(e) => {
                tracing::warn!(%cache_key, error = %e, "Failed to parse Planetary Computer SAS response");
                return None;
            }
        };

        tracing::info!(%cache_key, expiry = %data.expiry, "Issued fresh Planetary Computer SAS token");

        Some(SignedToken {
            query_params: data.token,
            expires_at: data.expiry,
        })
    }
}

/// Convenience type alias for Planetary Computer SAS middleware.
pub type PlanetarySasMiddleware = SasSigningMiddleware<PlanetaryComputerProvider>;

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;
    use reqwest_middleware::ClientBuilder;
    use serde_json::json;
    use wiremock::matchers::{method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[test]
    fn test_extract_cache_key_azure_url() {
        let provider = PlanetaryComputerProvider::new();

        let valid_url = Url::parse(
            "https://sentinel2l2a.blob.core.windows.net/sentinel-s2-l2a-cogs/21/L/YC/tile.tif",
        )
        .unwrap();
        assert_eq!(
            provider.extract_cache_key(&valid_url).as_deref(),
            Some("sentinel2l2a/sentinel-s2-l2a-cogs")
        );

        let public_url = Url::parse("https://example.com/bucket/file.tif").unwrap();
        assert!(provider.extract_cache_key(&public_url).is_none());
    }

    #[tokio::test]
    async fn test_middleware_signs_and_caches_token() {
        let mock_server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/api/sas/v1/token/127/sentinel-s2-l2a-cogs"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "token": "se=2099-01-01&sp=rl&sig=test_sig_123",
                "msft:expiry": (Utc::now() + Duration::hours(1)).to_rfc3339()
            })))
            .expect(1)
            .mount(&mock_server)
            .await;

        Mock::given(method("GET"))
            .and(path("/sentinel-s2-l2a-cogs/scene_b04.tif"))
            .and(query_param("sig", "test_sig_123"))
            .respond_with(ResponseTemplate::new(200).set_body_string("cog_bytes"))
            .expect(2)
            .mount(&mock_server)
            .await;

        let provider = PlanetaryComputerProvider::with_endpoints(
            format!("{}/api/sas/v1/token", mock_server.uri()),
            ".0.0.1",
        );

        let client = ClientBuilder::new(Client::new())
            .with(SasSigningMiddleware::new(provider))
            .build();

        let data_url = format!("{}/sentinel-s2-l2a-cogs/scene_b04.tif", mock_server.uri());

        let r1 = client.get(&data_url).send().await.unwrap();
        let r2 = client.get(&data_url).send().await.unwrap();

        assert_eq!(r1.status(), 200);
        assert_eq!(r2.status(), 200);
    }
}
