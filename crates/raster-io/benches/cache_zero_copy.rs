use criterion::{black_box, criterion_group, criterion_main, Criterion};
use raster_io::RasterCache;
use rkyv::{Archive, Deserialize, Serialize};
use tempfile::tempdir;

#[derive(Archive, Serialize, Deserialize)]
struct BenchLayer {
    width: usize,
    height: usize,
    data: Vec<f32>,
}

fn bench_rkyv_cache(c: &mut Criterion) {
    let dir = tempdir().unwrap();
    let cache = RasterCache::with_root(dir.path(), "bench").unwrap();
    let layer = BenchLayer {
        width: 1500,
        height: 1500,
        data: vec![0.75_f32; 1500 * 1500],
    };
    cache.save("layer_1500", &layer).unwrap();

    let mut group = c.benchmark_group("rkyv_load_1500x1500");

    group.bench_function("zero_copy_mmap", |b| {
        b.iter(|| {
            let mapped = cache
                .load_mmap::<BenchLayer>(black_box("layer_1500"))
                .unwrap();
            let archived = mapped.archived().unwrap();
            black_box(archived.data[1_000_000]);
        })
    });

    group.bench_function("deserialize_owned", |b| {
        b.iter(|| {
            let owned = cache
                .load_owned::<BenchLayer>(black_box("layer_1500"))
                .unwrap();
            black_box(owned.data[1_000_000]);
        })
    });

    group.finish();
}

criterion_group!(benches, bench_rkyv_cache);
criterion_main!(benches);
