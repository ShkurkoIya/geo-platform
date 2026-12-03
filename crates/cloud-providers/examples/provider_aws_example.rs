use cloud_providers::{GeoClientBuilder, StacCatalogClient, StacSearchQuery};
use raster_io::RemoteCog;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    // Public AWS Earth Search requires zero auth middlewares
    let http = GeoClientBuilder::new().build()?;
    let stac = StacCatalogClient::aws_earth_search(http.clone());

    let query = StacSearchQuery {
        collections: Some(vec!["sentinel-2-c1-l2a".to_string()]),
        bbox: Some([-46.35, -18.35, -46.15, -18.15]),
        datetime: Some("2024-08-01T00:00:00Z/2024-08-31T23:59:59Z".to_string()),
        limit: Some(10),
        ..Default::default()
    };

    let best_scene = stac.find_best_scene(&query, None, 15.0).await?;
    println!("Selected AWS scene ID: {}", best_scene.id);

    let red = best_scene.assets.get("red").ok_or("Missing 'red' asset")?;
    let cog = RemoteCog::open(&http, &red.href).await?;
    let (w, h) = cog.image_dimensions()?;
    println!("Opened public AWS S3 COG: {}x{}", w, h);

    Ok(())
}
