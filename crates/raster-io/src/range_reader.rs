use crate::error::{RasterIoError, RasterResult};
use async_tiff::TIFF;
use async_tiff::decoder::DecoderRegistry;
use async_tiff::error::{AsyncTiffError, AsyncTiffResult};
use async_tiff::metadata::TiffMetadataReader;
use async_tiff::metadata::cache::ReadaheadMetadataCache;
use async_tiff::reader::AsyncFileReader;
use async_trait::async_trait;
use bytes::Bytes;
use futures::future::try_join_all;
use reqwest_middleware::ClientWithMiddleware as Client;
use std::future::Future;
use std::ops::Range;
use std::sync::Arc;

#[derive(Clone, Debug)]
struct ReqwestRangeReader {
    client: Client,
    url: String,
}

#[async_trait]
impl AsyncFileReader for ReqwestRangeReader {
    async fn get_bytes(&self, range: Range<u64>) -> AsyncTiffResult<Bytes> {
        let range_header = format!("bytes={}-{}", range.start, range.end.saturating_sub(1));
        let resp = self
            .client
            .get(&self.url)
            .header(reqwest::header::RANGE, range_header)
            .send()
            .await
            .map_err(|e| AsyncTiffError::General(e.to_string()))?;

        let bytes = resp
            .bytes()
            .await
            .map_err(|e| AsyncTiffError::General(e.to_string()))?;

        Ok(bytes)
    }
}

pub struct RemoteCog {
    reader: Arc<dyn AsyncFileReader>,
    tiff: TIFF,
    pub tile_width: usize,
    pub tile_height: usize,
}

impl RemoteCog {
    pub async fn open(http: &Client, signed_url: &str) -> RasterResult<Self> {
        let reader: Arc<dyn AsyncFileReader> = Arc::new(ReqwestRangeReader {
            client: http.clone(),
            url: signed_url.to_string(),
        });

        let cache = ReadaheadMetadataCache::new(reader.clone());
        let mut meta = TiffMetadataReader::try_open(&cache).await?;
        let idfs = meta.read_all_ifds(&cache).await?;
        let tiff = TIFF::new(idfs, meta.endianness());

        let ifd = tiff.ifds().first().ok_or(RasterIoError::MissingIfd)?;
        let tile_width = ifd
            .tile_width()
            .ok_or(RasterIoError::MissingTileDimensions)? as usize;
        let tile_height = ifd
            .tile_height()
            .ok_or(RasterIoError::MissingTileDimensions)? as usize;

        Ok(Self {
            reader,
            tiff,
            tile_width,
            tile_height,
        })
    }

    pub fn image_dimensions(&self) -> RasterResult<(usize, usize)> {
        let ifd = self.tiff.ifds().first().ok_or(RasterIoError::MissingIfd)?;
        Ok((ifd.image_width() as usize, ifd.image_height() as usize))
    }

    async fn fetch_raw_tile_bytes(&self, tile_x: usize, tile_y: usize) -> Option<Vec<u8>> {
        let ifd = self.tiff.ifds().first()?;
        let tile = ifd
            .fetch_tile(tile_x, tile_y, self.reader.as_ref())
            .await
            .ok()?;
        let registry = DecoderRegistry::default();
        let decoded = tile.decode(&registry).ok()?;
        Some(decoded.data().as_ref().to_vec())
    }

    pub async fn fetch_tile_u8(&self, tx: usize, ty: usize) -> RasterResult<Vec<u8>> {
        let expected = self.tile_width * self.tile_height;
        let mut pixels = self.fetch_raw_tile_bytes(tx, ty).await.unwrap_or_default();
        pixels.resize(expected, 0_u8);
        Ok(pixels)
    }

    pub async fn fetch_tile_u16(&self, tx: usize, ty: usize) -> RasterResult<Vec<u16>> {
        let expected = self.tile_width * self.tile_height;
        let mut pixels: Vec<u16> = self
            .fetch_raw_tile_bytes(tx, ty)
            .await
            .unwrap_or_default()
            .chunks_exact(2)
            .map(|chunk| u16::from_le_bytes(chunk.try_into().unwrap()))
            .collect();
        pixels.resize(expected, 0_u16);
        Ok(pixels)
    }

    pub async fn fetch_tile_f32(&self, tx: usize, ty: usize) -> RasterResult<Vec<f32>> {
        let expected = self.tile_width * self.tile_height;
        let mut pixels: Vec<f32> = self
            .fetch_raw_tile_bytes(tx, ty)
            .await
            .unwrap_or_default()
            .chunks_exact(4)
            .map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap()))
            .collect();
        pixels.resize(expected, f32::NAN);
        Ok(pixels)
    }

    async fn fetch_grid_generic<T, F, Fut>(
        &self,
        center_tx: usize,
        center_ty: usize,
        radius: isize,
        default_val: T,
        fetcher: F,
    ) -> RasterResult<(Vec<T>, usize, usize, usize, usize)>
    where
        T: Copy,
        F: Fn(usize, usize) -> Fut,
        Fut: Future<Output = RasterResult<Vec<T>>>,
    {
        let (img_w, img_h) = self.image_dimensions()?;
        let max_tx = img_w.div_ceil(self.tile_width).saturating_sub(1);
        let max_ty = img_h.div_ceil(self.tile_height).saturating_sub(1);

        let start_tx = (center_tx as isize - radius).max(0) as usize;
        let start_ty = (center_ty as isize - radius).max(0) as usize;
        let end_tx = ((center_tx as isize + radius) as usize).min(max_tx);
        let end_ty = ((center_ty as isize + radius) as usize).min(max_ty);

        let cols = end_tx - start_tx + 1;
        let rows = end_ty - start_ty + 1;
        let total_w = cols * self.tile_width;
        let total_h = rows * self.tile_height;

        let mut tasks = Vec::with_capacity(cols * rows);
        for ty in start_ty..=end_ty {
            for tx in start_tx..=end_tx {
                let fut = fetcher(tx, ty);
                tasks.push(async move {
                    let data = fut.await?;
                    Ok::<(usize, usize, Vec<T>), RasterIoError>((tx, ty, data))
                });
            }
        }

        let tiles = try_join_all(tasks).await?;
        let mut stitched = vec![default_val; total_w * total_h];

        for (tx, ty, data) in tiles {
            let base_x = (tx - start_tx) * self.tile_width;
            let base_y = (ty - start_ty) * self.tile_height;
            for y in 0..self.tile_height {
                let src_start = y * self.tile_width;
                let dst_start = (base_y + y) * total_w + base_x;
                stitched[dst_start..dst_start + self.tile_width]
                    .copy_from_slice(&data[src_start..src_start + self.tile_width]);
            }
        }

        let offset_x = (center_tx - start_tx) * self.tile_width;
        let offset_y = (center_ty - start_ty) * self.tile_height;
        Ok((stitched, total_w, total_h, offset_x, offset_y))
    }

    pub async fn fetch_tile_grid_u8(
        &self,
        cx: usize,
        cy: usize,
        r: isize,
    ) -> RasterResult<(Vec<u8>, usize, usize, usize, usize)> {
        self.fetch_grid_generic(cx, cy, r, 0_u8, |tx, ty| self.fetch_tile_u8(tx, ty))
            .await
    }

    pub async fn fetch_tile_grid_u16(
        &self,
        cx: usize,
        cy: usize,
        r: isize,
    ) -> RasterResult<(Vec<u16>, usize, usize, usize, usize)> {
        self.fetch_grid_generic(cx, cy, r, 0_u16, |tx, ty| self.fetch_tile_u16(tx, ty))
            .await
    }

    pub async fn fetch_tile_grid_f32(
        &self,
        cx: usize,
        cy: usize,
        r: isize,
    ) -> RasterResult<(Vec<f32>, usize, usize, usize, usize)> {
        self.fetch_grid_generic(cx, cy, r, f32::NAN, |tx, ty| self.fetch_tile_f32(tx, ty))
            .await
    }
}
