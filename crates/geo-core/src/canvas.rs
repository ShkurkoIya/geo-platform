use crate::coords::{GeoPoint, WGS84_PROJ_STR};
use crate::error::{GeoCoreError, GeoResult};
use proj4rs::Proj;
use rkyv::{Archive, Deserialize as RkyvDeserialize, Serialize as RkyvSerialize};

#[derive(Clone, Archive, RkyvDeserialize, RkyvSerialize)]
pub struct GeoCanvas {
    pub width: usize,
    pub height: usize,
    pub origin_x: f64,
    pub origin_y: f64,
    pub res_x: f64,
    pub res_y: f64,
    pub canvas_origin_gx: usize,
    pub canvas_origin_gy: usize,
    pub center_px: f32,
    pub center_py: f32,
    pub utm_proj_str: String,
    #[rkyv(with = rkyv::with::Skip)]
    pub utm_proj: Option<Proj>,
    #[rkyv(with = rkyv::with::Skip)]
    pub wgs84_proj: Option<Proj>,
}

impl GeoCanvas {
    /// Getting projections objects after zero-copy loading from cache
    pub fn init_projections(&mut self) -> GeoResult<()> {
        if self.utm_proj.is_none() {
            self.utm_proj = Some(Proj::from_proj_string(&self.utm_proj_str)?);
        }
        if self.wgs84_proj.is_none() {
            self.wgs84_proj = Some(Proj::from_proj_string(WGS84_PROJ_STR)?);
        }
        Ok(())
    }

    /// Translate local canvas pixel in geo coordinates WGS84
    pub fn pixel_to_wgs84(&self, px: f64, py: f64) -> GeoResult<GeoPoint> {
        let utm = self
            .utm_proj
            .as_ref()
            .ok_or(GeoCoreError::ProjectionNotInitialized)?;
        let wgs = self
            .wgs84_proj
            .as_ref()
            .ok_or(GeoCoreError::ProjectionNotInitialized)?;

        let utm_x = self.origin_x + ((self.canvas_origin_gx as f64) + px) * self.res_x;
        let utm_y = self.origin_y + ((self.canvas_origin_gy as f64) + py) * self.res_y;
        let mut pt = (utm_x, utm_y, 0.0);
        proj4rs::transform::transform(utm, wgs, &mut pt)?;

        GeoPoint::new(pt.0.to_degrees(), pt.1.to_degrees())
    }

    /// Translate geo coordinates WGS84 to local canvas pixel
    pub fn wgs84_to_pixel(&self, point: GeoPoint) -> GeoResult<(f64, f64)> {
        let utm = self
            .utm_proj
            .as_ref()
            .ok_or(GeoCoreError::ProjectionNotInitialized)?;
        let wgs = self
            .wgs84_proj
            .as_ref()
            .ok_or(GeoCoreError::ProjectionNotInitialized)?;
        let mut pt = (point.lon.to_radians(), point.lat.to_radians(), 0.0);
        proj4rs::transform::transform(wgs, utm, &mut pt)?;

        let px = (pt.0 - self.origin_x) / self.res_x - (self.canvas_origin_gx as f64);
        let py = (pt.1 - self.origin_y) / self.res_y - (self.canvas_origin_gy as f64);

        Ok((px, py))
    }

    /// Fast grid resample with another ratio (20m/30m -> 10m) using nearest neighbor method
    pub fn resample_nearest(
        &self,
        src: &[f32],
        src_w: usize,
        src_h: usize,
        scale_ratio: f64,
    ) -> GeoResult<Vec<f32>> {
        if src_w == 0 || src_h == 0 || src.len() != src_w * src_h {
            return Err(GeoCoreError::InvalidGridDimensions {
                width: src_w,
                height: src_h,
            });
        }
        let mut out = vec![f32::NAN; self.width * self.height];
        for y in 0..self.height {
            let sy = ((y as f64) * scale_ratio).floor() as usize;
            if sy >= src_h {
                continue;
            }
            let row_offset = y * self.width;
            let src_row_offset = sy * src_w;
            for x in 0..self.width {
                let sx = ((x as f64) * scale_ratio).floor() as usize;
                if sx < src_w {
                    out[row_offset + x] = src[src_row_offset + sx];
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pixel_wgs84_roundtrip() {
        let mut canvas = GeoCanvas {
            width: 1000,
            height: 1000,
            origin_x: 400_000.0,
            origin_y: 8_200_000.0,
            res_x: 10.0,
            res_y: -10.0,
            canvas_origin_gx: 100,
            canvas_origin_gy: 200,
            center_px: 500.0,
            center_py: 500.0,
            utm_proj_str: "+proj=utm +zone=23 +south +datum=WGS84 +units=m +no_defs".to_string(),
            utm_proj: None,
            wgs84_proj: None,
        };
        canvas.init_projections().unwrap();

        let geo = canvas.pixel_to_wgs84(250.5, 410.25).unwrap();
        let (px, py) = canvas.wgs84_to_pixel(geo).unwrap();

        assert!((px - 250.5).abs() < 1e-6);
        assert!((py - 410.25).abs() < 1e-6);
    }
}
