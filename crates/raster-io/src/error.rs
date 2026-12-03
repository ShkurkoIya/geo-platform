use thiserror::Error;

#[derive(Error, Debug)]
pub enum RasterIoError {
    #[error("HTTP request error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("HTTP middleware error: {0}")]
    Middleware(#[from] reqwest_middleware::Error),

    #[error("Error decoding COG/TIFF: {0}")]
    Tiff(#[from] async_tiff::error::AsyncTiffError),

    #[error("COG dir IFD is not exists")]
    MissingIfd,

    #[error("Cannot find metadata for tile size (tile_width / tile_height)")]
    MissingTileDimensions,

    #[error("Cache IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialize/validation rkyv error: {0}")]
    Rkyv(String),
}

pub type RasterResult<T> = Result<T, RasterIoError>;
