use og_core::glam::Vec3;
use og_env::river::{River, Station};
fn main() {
    for (length, width, wiggle, step) in [(33., 2.3, 0.25, 0.25), (160., 6., 3., 1.), (800., 12., 0., 8.), (800., 12., 20., 1.), (800., 100., 60., 4.), (2000., 20., 60., 2.)] {
        let n = (length / step) as usize;
        let st: Vec<_> = (0..=n).map(|k| { let x = k as f32 * step; Station {
            at: Vec3::new(x, 20. - 0.004 * x, wiggle * (x * 6.28 / (width * 14.)).sin()), width, depth: width / 6., speed: 1., white: 0., flow: None } }).collect();
        let calls = std::cell::Cell::new(0u64);
        let bed = |p: Vec3| { calls.set(calls.get() + 1); p.y - width / 6. + 0.3 * (p.x * 0.9).sin() * (p.z * 1.1).cos() };
        let mut best = f64::MAX;
        for _ in 0..3 { calls.set(0); let t = std::time::Instant::now(); std::hint::black_box(River::over_bed(&st, Some(&bed)).unwrap()); best = best.min(t.elapsed().as_secs_f64()); }
        let r = River::over_bed(&st, Some(&bed)).unwrap();
        println!("{length} m x {width} m, {} stations: {:.1} ms, bed read {} times, {} cells", st.len(), best * 1e3, calls.get()/2, r.columns().count());
    }
}
