use thiserror::Error;

#[derive(Error, Debug)]
pub enum CloudProviderError {
    #[error("Failed to build HTTP client: {0}")]
    ClientBuild(#[source] reqwest::Error),

    #[error("HTTP middleware request failed: {0}")]
    Middleware(#[from] reqwest_middleware::Error),

    #[error("HTTP request failed: {0}")]
    Reqwest(#[from] reqwest::Error),

    #[error("JSON serialization/deserialization failed: {0}")]
    SerdeJson(#[from] serde_json::Error),

    #[error("STAC catalog returned non-success status {status}: {body}")]
    CatalogHttpStatus { status: u16, body: String },

    #[error("No matching STAC scene found for the requested criteria")]
    NoSceneFound,

    #[error("Missing required STAC asset: {0}")]
    MissingAsset(String),
}

pub type CloudResult<T> = Result<T, CloudProviderError>;
