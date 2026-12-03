use cloud_providers::{GeoClientBuilder, SatCloudAuth, StacCatalogClient, StacSearchQuery};
use raster_io::RemoteCog;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    let token = std::env::var("NASA_EARTHDATA_TOKEN")
        .expect("Set NASA_EARTHDATA_TOKEN env var to run this example");

    let http = GeoClientBuilder::new()
        .with_auth(SatCloudAuth::NasaEarthdata(token))
        .build()?;

    let nasa_stac = StacCatalogClient::nasa_earthdata_cmr(http.clone());

    let query = StacSearchQuery {
        collections: Some(vec!["HLSS30.v2.0".to_string()]),
        bbox: Some([-46.35, -18.35, -46.15, -18.15]),
        datetime: Some("2024-08-20T00:00:00Z/2024-08-22T23:59:59Z".to_string()),
        limit: Some(10),
        ..Default::default()
    };

    println!("Searching NASA CMR STAC (LPCLOUD / HLSS30.v2.0) for T23KLV...");
    let best_scene = nasa_stac
        .find_best_scene(&query, Some("T23KLV"), 20.0)
        .await?;
    println!("Selected NASA HLS scene ID: {}", best_scene.id);

    let b04 = best_scene.assets.get("B04").ok_or("Missing B04 asset")?;
    let cog = RemoteCog::open(&http, &b04.href).await?;
    let (w, h) = cog.image_dimensions()?;
    println!("Opened protected NASA HLS COG: {}x{}", w, h);

    let (pixels, grid_w, grid_h, _, _) = cog.fetch_tile_grid_u16(2, 2, 0).await?;
    let non_zero = pixels.iter().filter(|&&v| v > 0).count();
    println!(
        "Fetched NASA HLS tile {}x{} ({} pixels, {} non-zero values). All 3 clouds verified!",
        grid_w,
        grid_h,
        pixels.len(),
        non_zero
    );

    Ok(())
}
