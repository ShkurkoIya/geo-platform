use crate::coords::GeoPoint;

const EARTH_RADIUS_M: f64 = 6_371_000.0;

/// Distance on earth in meters (haversinus)
#[inline]
pub fn haversinus_m(p1: GeoPoint, p2: GeoPoint) -> f64 {
    let dlat = (p2.lat - p1.lat).to_radians();
    let dlon = (p2.lon - p1.lon).to_radians();
    let lat1 = p1.lat.to_radians();
    let lat2 = p2.lat.to_radians();

    let a = (dlat * 0.5).sin().powi(2) + lat1.cos() * lat2.cos() * (dlon * 0.5).sin().powi(2);
    2.0 * EARTH_RADIUS_M * a.sqrt().atan2((1.0 - a).sqrt())
}
