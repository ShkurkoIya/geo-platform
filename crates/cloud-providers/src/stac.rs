use crate::error::{CloudProviderError, CloudResult};
use oxigeo_stac::Item;
use reqwest::header::CONTENT_TYPE;
use reqwest_middleware::ClientWithMiddleware;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Standard STAC Item Search POST payload compatible with OGC / STAC API 1.0+.
#[derive(Debug, Clone, Serialize, Default)]
pub struct StacSearchQuery {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collections: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bbox: Option<[f64; 4]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub datetime: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub query: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct StacSearchResponse {
    #[serde(default)]
    features: Vec<Item>,
}

/// Universal STAC API 1.0+ client combining `oxigeo-stac` models with `ClientWithMiddleware` (SAS auth).
pub struct StacCatalogClient {
    base_url: String,
    http: ClientWithMiddleware,
}

impl StacCatalogClient {
    pub fn new(base_url: impl Into<String>, http: ClientWithMiddleware) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            http,
        }
    }

    pub fn nasa_earthdata_cmr(http: ClientWithMiddleware) -> Self {
        Self::new("https://cmr.earthdata.nasa.gov/stac/LPCLOUD", http)
    }

    pub fn planetary_computer(http: ClientWithMiddleware) -> Self {
        Self::new("https://planetarycomputer.microsoft.com/api/stac/v1", http)
    }

    pub fn aws_earth_search(http: ClientWithMiddleware) -> Self {
        Self::new("https://earth-search.aws.element84.com/v1", http)
    }

    /// Executes `POST /search` and deserializes features into strongly-typed `oxigeo_stac::Item`s.
    pub async fn search(&self, query: &StacSearchQuery) -> CloudResult<Vec<Item>> {
        let search_url = format!("{}/search", self.base_url);
        let payload = serde_json::to_vec(query)?;

        let resp = self
            .http
            .post(&search_url)
            .header(CONTENT_TYPE, "application/json")
            .body(payload)
            .send()
            .await?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(CloudProviderError::CatalogHttpStatus {
                status: status.as_u16(),
                body,
            });
        }

        let bytes = resp.bytes().await?;
        let collection: StacSearchResponse = serde_json::from_slice(&bytes)?;
        Ok(collection.features)
    }

    /// Finds the least cloudy scene matching optional tile substring and maximum nodata percentage.
    pub async fn find_best_scene(
        &self,
        params: &StacSearchQuery,
        required_tile_substr: Option<&str>,
        max_nodata_pct: f64,
    ) -> CloudResult<Item> {
        let items = self.search(params).await?;

        items
            .into_iter()
            .filter(|item| {
                let tile_ok = match required_tile_substr {
                    Some(t) => item.id.contains(t),
                    None => true,
                };
                let props_val = serde_json::to_value(&item.properties).unwrap_or(Value::Null);
                let nodata = props_val
                    .get("s2:nodata_pixel_percentage")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);

                tile_ok && nodata <= max_nodata_pct
            })
            .min_by(|a, b| {
                let ca = extract_cloud_cover(a);
                let cb = extract_cloud_cover(b);
                ca.partial_cmp(&cb).unwrap_or(std::cmp::Ordering::Equal)
            })
            .ok_or(CloudProviderError::NoSceneFound)
    }
}

fn extract_cloud_cover(item: &Item) -> f64 {
    serde_json::to_value(&item.properties)
        .ok()
        .and_then(|v| v.get("eo:cloud_cover").and_then(|c| c.as_f64()))
        .unwrap_or(100.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::Client;
    use reqwest_middleware::ClientBuilder;
    use serde_json::json;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn test_find_best_scene_picks_clearest_valid_item() {
        let mock_server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/search"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "type": "FeatureCollection",
                "features": [
                    {
                        "type": "Feature",
                        "stac_version": "1.0.0",
                        "id": "S2A_MSIL2A_20240501_T21LYC_cloudy",
                        "geometry": null,
                        "properties": {
                            "datetime": "2024-05-01T13:00:00Z",
                            "eo:cloud_cover": 28.4,
                            "s2:nodata_pixel_percentage": 1.2
                        },
                        "links": [],
                        "assets": {
                            "B04": { "href": "https://example.com/cloudy.tif" }
                        }
                    },
                    {
                        "type": "Feature",
                        "stac_version": "1.0.0",
                        "id": "S2B_MSIL2A_20240510_T21LYC_clear",
                        "geometry": null,
                        "properties": {
                            "datetime": "2024-05-10T13:00:00Z",
                            "eo:cloud_cover": 2.1,
                            "s2:nodata_pixel_percentage": 0.4
                        },
                        "links": [],
                        "assets": {
                            "B04": { "href": "https://example.com/clear.tif" }
                        }
                    },
                    {
                        "type": "Feature",
                        "stac_version": "1.0.0",
                        "id": "S2A_MSIL2A_20240515_T21LYC_high_nodata",
                        "geometry": null,
                        "properties": {
                            "datetime": "2024-05-15T13:00:00Z",
                            "eo:cloud_cover": 0.0,
                            "s2:nodata_pixel_percentage": 92.0
                        },
                        "links": [],
                        "assets": {
                            "B04": { "href": "https://example.com/nodata.tif" }
                        }
                    }
                ]
            })))
            .expect(1)
            .mount(&mock_server)
            .await;

        let http = ClientBuilder::new(Client::new()).build();
        let stac = StacCatalogClient::new(mock_server.uri(), http);

        let query = StacSearchQuery {
            collections: Some(vec!["sentinel-2-l2a".to_string()]),
            bbox: Some([-46.5, -18.5, -46.0, -18.0]),
            limit: Some(10),
            ..Default::default()
        };

        let best = stac
            .find_best_scene(&query, Some("T21LYC"), 15.0)
            .await
            .expect("Expected clearest valid scene");

        assert_eq!(best.id, "S2B_MSIL2A_20240510_T21LYC_clear");
        let href = best
            .assets
            .get("B04")
            .map(|a| a.href.as_str())
            .expect("Missing B04 href");
        assert_eq!(href, "https://example.com/clear.tif");
    }

    #[tokio::test]
    async fn test_search_propagates_catalog_http_error() {
        let mock_server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/search"))
            .respond_with(ResponseTemplate::new(503).set_body_string("Service Unavailable"))
            .expect(1)
            .mount(&mock_server)
            .await;

        let http = ClientBuilder::new(Client::new()).build();
        let stac = StacCatalogClient::new(mock_server.uri(), http);

        let err = stac.search(&StacSearchQuery::default()).await.unwrap_err();
        assert!(matches!(
            err,
            CloudProviderError::CatalogHttpStatus { status: 503, .. }
        ));
    }
}

