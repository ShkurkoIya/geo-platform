use crate::error::{RasterIoError, RasterResult};
use memmap2::Mmap;
use rkyv::{
    api::high::{HighDeserializer, HighSerializer, HighValidator},
    bytecheck::CheckBytes,
    rancor::Error as RkyvError,
    ser::allocator::ArenaHandle,
    util::AlignedVec,
    Archive, Deserialize, Serialize,
};
use std::fs::{self, File};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

/// Обёртка над замапленным файлом на диске для zero-copy доступа (0 аллокаций)
pub struct MappedArchive<T: Archive> {
    mmap: Mmap,
    _marker: PhantomData<T>,
}

impl<T> MappedArchive<T>
where
    T: Archive,
    T::Archived: for<'a> CheckBytes<HighValidator<'a, RkyvError>>,
{
    pub fn archived(&self) -> RasterResult<&T::Archived> {
        rkyv::access::<T::Archived, RkyvError>(&self.mmap)
            .map_err(|e| RasterIoError::Rkyv(e.to_string()))
    }
}

pub struct RasterCache {
    base_dir: PathBuf,
}

impl RasterCache {
    pub fn new(namespace: &str) -> RasterResult<Self> {
        Self::with_root(".cache", namespace)
    }

    pub fn with_root(root: impl AsRef<Path>, namespace: &str) -> RasterResult<Self> {
        let safe_ns: String = namespace
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let base_dir = root.as_ref().join(safe_ns);
        fs::create_dir_all(&base_dir)?;
        Ok(Self { base_dir })
    }

    pub fn save<T>(&self, key: &str, data: &T) -> RasterResult<()>
    where
        T: for<'a> Serialize<HighSerializer<AlignedVec, ArenaHandle<'a>, RkyvError>>,
    {
        let bytes =
            rkyv::to_bytes::<RkyvError>(data).map_err(|e| RasterIoError::Rkyv(e.to_string()))?;
        let path = self.base_dir.join(format!("{}.rkyv", key));
        fs::write(path, bytes)?;
        Ok(())
    }

    pub fn load_mmap<T>(&self, key: &str) -> Option<MappedArchive<T>>
    where
        T: Archive,
        T::Archived: for<'a> CheckBytes<HighValidator<'a, RkyvError>>,
    {
        let path = self.base_dir.join(format!("{}.rkyv", key));
        let file = File::open(path).ok()?;
        let mmap = unsafe { Mmap::map(&file).ok()? };
        let archive = MappedArchive {
            mmap,
            _marker: PhantomData,
        };
        archive.archived().ok()?;
        Some(archive)
    }

    pub fn load_owned<T>(&self, key: &str) -> Option<T>
    where
        T: Archive,
        T::Archived: for<'a> CheckBytes<HighValidator<'a, RkyvError>>
            + Deserialize<T, HighDeserializer<RkyvError>>,
    {
        let archive = self.load_mmap::<T>(key)?;
        let archived = archive.archived().ok()?;
        rkyv::deserialize::<T, RkyvError>(archived).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[derive(Archive, Serialize, Deserialize, Debug, PartialEq)]
    struct DummyRaster {
        width: usize,
        height: usize,
        pixels: Vec<f32>,
    }

    #[test]
    fn test_zero_copy_cache_roundtrip() {
        let dir = tempdir().unwrap();
        let cache = RasterCache::with_root(dir.path(), "test_ns").unwrap();

        let original = DummyRaster {
            width: 512,
            height: 512,
            pixels: vec![0.42; 512 * 512],
        };

        cache.save("scene_0", &original).unwrap();

        // Zero-copy доступ без выделения памяти под Vec<f32>
        let mapped = cache.load_mmap::<DummyRaster>("scene_0").unwrap();
        let archived = mapped.archived().unwrap();
        assert_eq!(archived.width.to_native(), 512);
        assert_eq!(archived.pixels.len(), 512 * 512);
        assert!((archived.pixels[100].to_native() - 0.42).abs() < 1e-6);
    }
}
