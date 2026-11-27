use thiserror::Error;

#[derive(Error, Debug)]
pub enum GeoCoreError {
    #[error("Error initialization projection PROJ: {0}")]
    ProjInit(#[from] proj4rs::errors::Error),

    #[error("Projection is not initialized (call init_projections after deserialization)")]
    ProjectionNotInitialized,

    #[error("The size of raster grid is not valid: {width}x{height}")]
    InvalidGridDimensions { width: usize, height: usize },

    #[error("Coordinates have not valid range of WGS84: lon={lon}, lat={lat}")]
    InvalidCoordinates { lon: f64, lat: f64 },
}

pub type GeoResult<T> = Result<T, GeoCoreError>;
