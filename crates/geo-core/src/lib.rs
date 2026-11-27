//! geo-core library

pub mod canvas;
pub mod coords;
pub mod error;
pub mod geodesy;

pub use canvas::GeoCanvas;
pub use coords::{BoundingBox, GeoPoint};
pub use error::{GeoCoreError, GeoResult};
pub use geodesy::haversinus_m;
