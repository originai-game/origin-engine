
#[test]
fn scratch_ribbon() {
    use og_env::river::Station;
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
            "S" => st.push(Station {
                at: Vec3::new(v[0], v[1], v[2]), width: v[3], speed: v[4], white: v[5], depth: v[6],
                flow: None, // NEW
            }),
            "G" => origin = Vec2::new(v[0], v[1]),
            _ => { beds[usize::from(v[0] > 7.5)].entry((v[1] as i32, v[2] as i32)).or_insert(v[3]); }
        }
    }
    let missed = std::cell::Cell::new(0);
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
        missed.set(missed.get() + 1);
        p.y
    };
    let t = std::time::Instant::now();
    let mut r = River::over_bed(&st, Some(&bed)).unwrap();

    let mut sweep = sweep(&r, Course::of(&r, true));
    eprintln!("RIB vertices {} rows {}", sweep.vertices.len(), sweep.course.points.len());
    let mut ms = vec![];
    let mut hash = 0u64;
    for k in 0..600 {
        r.advance(1. / 60.);
        let t = std::time::Instant::now();
        let m = ribbon(&r, &mut sweep);
        ms.push(t.elapsed().as_secs_f32() * 1e3);
        if k % 100 == 99 { for v in &m.vertices { hash = (hash ^ u64::from(v.position[1].to_bits())).wrapping_mul(0x100000001b3); } }
        if k == 599 { let mut o = String::new(); for v in &m.vertices { o += &format!("{} {} {} {}\n", v.position[1], v.normal[0], v.normal[1], v.normal[2]); } std::fs::write(std::env::var("OUT").unwrap(), o).unwrap(); }
    }
    ms[1..].sort_by(f32::total_cmp);
    let t = std::time::Instant::now();
    for _ in 0..100 { std::hint::black_box(r.surface()); }
    eprintln!("RIB first {:.2} p50 {:.2} p95 {:.2} max {:.2} surface {:.3} ms heights {hash:x}", ms[0], ms[300], ms[570], ms[599], t.elapsed().as_secs_f32() * 10.);
}
