use criterion::{black_box, criterion_group, criterion_main, Criterion};
use geo_core::GeoCanvas;

fn bench_resample_and_proj(c: &mut Criterion) {
    let mut canvas = GeoCanvas {
        width: 1500,
        height: 1500,
        origin_x: 400_000.0,
        origin_y: 8_200_000.0,
        res_x: 10.0,
        res_y: -10.0,
        canvas_origin_gx: 0,
        canvas_origin_gy: 0,
        center_px: 750.0,
        center_py: 750.0,
        utm_proj_str: "+proj=utm +zone=23 +south +datum=WGS84 +units=m +no_defs".to_string(),
        utm_proj: None,
        wgs84_proj: None,
    };
    canvas.init_projections().unwrap();

    let src_20m = vec![0.65_f32; 750 * 750];

    c.bench_function("resample_20m_to_10m_1500x1500", |b| {
        b.iter(|| {
            let res = canvas
                .resample_nearest(black_box(&src_20m), 750, 750, 0.5)
                .unwrap();
            black_box(res);
        })
    });

    c.bench_function("pixel_to_wgs84_1000_pts", |b| {
        b.iter(|| {
            for i in 0..1000 {
                let pt = canvas
                    .pixel_to_wgs84(black_box(i as f64), black_box(i as f64))
                    .unwrap();
                black_box(pt);
            }
        })
    });
}

criterion_group!(benches, bench_resample_and_proj);
criterion_main!(benches);

