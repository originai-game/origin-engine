
#[test]
fn scratch_cpu() {
    use std::collections::HashMap;
    let text = std::fs::read_to_string("/tmp/river-dump/0.txt").unwrap();
    let mut st = vec![];
    let mut beds: [HashMap<(i32, i32), f32>; 2] = Default::default();
    let mut origin = Vec2::ZERO;
    for l in text.lines() {
        let mut w = l.split_whitespace();
        let k = w.next().unwrap();
        let v: Vec<f32> = w.map(|x| x.parse().unwrap()).collect();
        match k {
            "S" => st.push(Station { at: Vec3::new(v[0], v[1], v[2]), width: v[3], speed: v[4], white: v[5], depth: v[6], flow: None }),
            "G" => origin = Vec2::new(v[0], v[1]),
            _ => { beds[usize::from(v[0] > 7.5)].entry((v[1] as i32, v[2] as i32)).or_insert(v[3]); }
        }
    }
    let bed = |p: Vec3| {
        let g = (p.xz() - origin) / 0.02;
        let (x, y) = (g.x.floor() as i32, g.y.floor() as i32);
        let map = &beds[usize::from(p.y < 3.)];
        for r in 0..12i32 {
            let mut best = (f32::MAX, 0.);
            for a in -r..=r { for b in -r..=r {
                if a.abs().max(b.abs()) != r { continue }
                if let Some(h) = map.get(&(x + a, y + b)) {
                    let d = Vec2::new(a as f32, b as f32).length();
                    if d < best.0 { best = (d, *h) }
                }
            }}
            if best.0 < f32::MAX { return best.1 }
        }
        p.y
    };
    let mut r = River::over_bed(&st, Some(&bed)).unwrap();
    for c in &r.channels { eprintln!("CPU channel cells {} faces {}", c.grid.cells.len(), c.grid.count_faces()); }
    let mut ms = vec![];
    let mut hash = 0u64;
    for k in 0..1200 {
        let t = std::time::Instant::now();
        r.advance(1. / 60.);
        ms.push(t.elapsed().as_secs_f32() * 1e3);
        if k % 300 == 299 {
            for c in r.columns() { for v in c { hash = (hash ^ u64::from(v.to_bits())).wrapping_mul(0x100000001b3); } }
            let m = &mut ms[k - 299..]; m.sort_by(f32::total_cmp);
            let o = r.outflow(r.channels[0].segments.end).map(|o| o.0);
            eprintln!("CPU ticks {k} p50 {:.3} p95 {:.3} hash {hash:x} passes {} outflow {o:?}", m[150], m[285], shallow::PASSES.swap(0, std::sync::atomic::Ordering::Relaxed) as f32 / 300.);
        }
    }
    let t = std::time::Instant::now();
    for _ in 0..100 { std::hint::black_box(r.clone()); }
    eprintln!("CPU clone {:.3} ms", t.elapsed().as_secs_f32() * 10.);
}
