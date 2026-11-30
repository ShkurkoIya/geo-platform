//! raster-io library

pub mod cache;
pub mod error;
pub mod range_reader;

pub use cache::{MappedArchive, RasterCache};
pub use error::{RasterIoError, RasterResult};
pub use range_reader::RemoteCog;
