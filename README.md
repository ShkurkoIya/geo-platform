cat << 'EOF' > README.md
# geo-platform

Modular Rust workspace for streaming Cloud-Optimized GeoTIFF (COG) ingestion, zero-copy raster caching, and geospatial anomaly analytics.

## Architecture

```text
geo-platform/
├── crates/                 # Core libraries (thiserror + tracing)
│   ├── geo-core/           # Projections (PROJ), GeoCanvas, grid resampling, geodesy
│   ├── raster-io/          # Streaming HTTP Range COG reader & zero-copy rkyv cache
│   ├── cloud-providers/    # STAC catalog clients & cloud auth (Planetary Computer, NASA CMR)
│   ├── geo-db/             # PostGIS connection pool, spatial queries & migrations (SQLx)
│   └── h2-engine/          # Multi-scale morphological anomaly detection & scoring
└── apps/                   # Entrypoints (anyhow + clap / axum)
    ├── geo-cli/            # Unified CLI aggregator
    ├── geo-server/         # Axum REST API
    └── geo-mcp/            # MCP server integration
```

## Quick Start

```bash
# Check workspace compilation
cargo check --workspace

# Run unit tests & Criterion benchmarks
cargo test -p geo-core
cargo bench -p geo-core

# Run unified CLI
cargo run -p geo-cli -- h2 scan --lat -16.365 --lon -45.185
```

## Status
- [x] Workspace layout & unified dependency stack (`thiserror`, `tracing`, `clap`, `sqlx`, `axum`, `rkyv`)
- [x] `geo-core`: coordinate transforms (`proj4rs`), `GeoCanvas`, grid resampling & `Criterion` benchmarks
- [ ] `raster-io`: streaming HTTP Range COG reader & zero-copy `mmap` cache
- [ ] `cloud-providers`: Planetary Computer SAS & NASA CMR connectors
- [ ] `geo-db`: PostGIS schema & spatial fault filtering
- [ ] `h2-engine` & `geo-server`: domain pipelines and HTTP API
EOF

git add README.md && git commit -m "docs: add initial workspace README"

