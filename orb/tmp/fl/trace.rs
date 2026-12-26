
#[test]
fn debris_trace() {
    let renderer = crate::Renderer::new_blocking(&crate::RenderDesc { allow_software: true, ..Default::default() }).unwrap();
    let mut gpu = Device(renderer, DebrisLayer::default(), 0);
    let inv = slab_at().inverse();
    for (name, ground) in grounds() {
        if !["hull plank", "thin cliff"].contains(&name) { continue; }
        let last = if name == "thin cliff" { 60 } else { 100 };
        for speed in [15.0f32, 30.0, 40.0, 55.0] {
            let mut paths: Vec<Vec<Vec3>> = vec![];
            for ticks in [last] {
                TRACE.with(|t| t.borrow_mut().clear());
                gpu.debris(&ground, speed, ticks);
                paths = TRACE.with(|t| t.borrow().clone());
            }
            let depth = |t: usize, k: usize| -inv.transform_point3(paths[t][k] - Vec3::Y * risen(t as u64)).y;
            let end = paths.len() - 1;
            let bad: Vec<usize> = (0..256).filter(|&k| { let p = inv.transform_point3(paths[end][k] - Vec3::Y * risen(end as u64)); p.x.abs() < HALF - 1.0 && p.z.abs() < HALF - 1.0 && -p.y > 0.026 }).collect();
            eprintln!("TRACE {name} {speed}: {} bad", bad.len());
            for &k in bad.iter().take(3) {
                let first = (0..=end).find(|&t| t > 1 && depth(t, k) > 0.1).unwrap_or(end);
                eprintln!(" chip {k} through at {first}");
                for t in first.saturating_sub(6)..=(first + 2).min(end) { eprintln!("   {t}: over {:.4} at {:.3?}", -depth(t, k), paths[t][k]); }
            }
        }
    }
}
thread_local! { static TRACE: std::cell::RefCell<Vec<Vec<Vec3>>> = const { std::cell::RefCell::new(Vec::new()) }; }
