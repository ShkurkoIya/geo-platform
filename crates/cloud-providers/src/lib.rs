//! cloud-providers library

pub mod bearer;
pub mod client;
pub mod error;
pub mod nasa;
pub mod planetary;
pub mod sas;
pub mod stac;

pub use bearer::{BearerAuthMiddleware, BearerTokenProvider};
pub use client::{GeoClientBuilder, SatCloudAuth, build_authenticated_client};
pub use error::{CloudProviderError, CloudResult};
pub use nasa::{NasaEarthdataMiddleware, NasaEarthdataProvider};
pub use planetary::{PlanetaryComputerProvider, PlanetarySasMiddleware};
pub use sas::{SasSigningMiddleware, SasTokenProvider, SignedToken};
pub use stac::{StacCatalogClient, StacSearchQuery};
