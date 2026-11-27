use crate::error::{GeoCoreError, GeoResult};
use rkyv::{Archive, Deserialize as RkyvDeserialize, Serialize as RkyvSerialize};
use serde::{Deserialize, Serialize};

pub const WGS84_PROJ_STR: &str = "+proj=longlat +datum=WGS84 +no_defs";

#[derive(
    Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Archive, RkyvSerialize, RkyvDeserialize,
)]
pub struct GeoPoint {
    pub lon: f64,
    pub lat: f64,
}

impl GeoPoint {
    pub fn new(lon: f64, lat: f64) -> GeoResult<Self> {
        if !(-180.0..=180.0).contains(&lon) || !(-90.0..=90.0).contains(&lat) {
            return Err(GeoCoreError::InvalidCoordinates { lon, lat });
        }
        Ok(Self { lon, lat })
    }
}

#[derive(
    Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Archive, RkyvDeserialize, RkyvSerialize,
)]
pub struct BoundingBox {
    pub min_lon: f64,
    pub min_lat: f64,
    pub max_lon: f64,
    pub max_lat: f64,
}

impl BoundingBox {
    pub fn from_center_radius_m(center: GeoPoint, radius_m: f64) -> Self {
        let dlat = radius_m / 111_320.0;
        let dlon = radius_m / (111_320.0 * center.lat.to_radians().cos().max(0.01));
        Self {
            min_lon: center.lon - dlon,
            min_lat: center.lat + dlat,
            max_lon: center.lon + dlon,
            max_lat: center.lat + dlat,
        }
    }

    pub fn to_array(&self) -> [f64; 4] {
        [self.min_lon, self.min_lat, self.max_lon, self.max_lat]
    }
}

impl From<GeoPoint> for geo_types::Point<f64> {
    fn from(p: GeoPoint) -> Self {
        geo_types::Point::new(p.lon, p.lat)
    }
}

impl From<BoundingBox> for geo_types::Rect<f64> {
    fn from(b: BoundingBox) -> Self {
        geo_types::Rect::new(
            geo_types::Coord {
                x: b.min_lon,
                y: b.min_lat,
            },
            geo_types::Coord {
                x: b.max_lon,
                y: b.max_lat,
            },
        )
    }
}
