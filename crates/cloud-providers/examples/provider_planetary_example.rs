use cloud_providers::{GeoClientBuilder, SatCloudAuth, StacCatalogClient, StacSearchQuery};
use raster_io::RemoteCog;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    let http = GeoClientBuilder::new()
        .with_auth(SatCloudAuth::PlanetaryComputer)
        .build();
    let stac = StacCatalogClient::planetary_computer(http.clone());

    let query = StacSearchQuery {
        collections: Some(vec!["sentinel-2-l2a".to_string()]),
        bbox: Some([-46.35, -18.35, -46.15, -18.15]),
        datetime: Some("2024-05-01T00:00:00Z/2024-09-30T23:59:59Z".to_string()),
        limit: Some(25),
        ..Default::default()
    };

    let best_scene = stac.find_best_scene(&query, None, 15.0).await?;
    println!("Selected Planetary Computer scene ID: {}", best_scene.id);

    let b04 = best_scene.assets.get("B04").ok_or("Missing B04 asset")?;
    let cog = RemoteCog::open(&http, &b04.href).await?;
    let (w, h) = cog.image_dimensions()?;
    println!("Opened COG via SAS middleware: {}x{}", w, h);

    Ok(())
}

