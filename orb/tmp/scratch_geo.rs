
#[test]
fn scratch_geo() {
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
    for _ in 0..228 { r.advance(1. / 60.); }
    let m = ribbon(&r, &mut sweep);
    let eye = Vec3::new(119.6, 1.78, 2.4);
    let f = (Vec3::new(119.94773, 1.5122787, 1.501441) - eye).normalize();
    let right = f.cross(Vec3::new(0.0966222, 0.9634966, -0.2496775)).normalize();
    let up = right.cross(f);
    let t = (25.5f32).to_radians().tan();
    let surface = r.surface();
    let mut out = String::new();
    for reach in &sweep.reaches {
        for row in reach.rows.clone() { for k in 0..SECTION {
            let i = reach.base + (row - reach.rows.start) * SECTION + k;
            let p = Vec3::from(m.vertices[i].position);
            let d = p - eye;
            let z = d.dot(f);
            if z < 0.1 { continue }
            let x = 960. + 540. * d.dot(right) / z / t;
            let y = 540. - 540. * d.dot(up) / z / t;
            let w = sweep.spots[i].as_ref().map(|s| surface.at(&s.at));
            let b = bed(p);
            out += &format!("{row} {k} px {x:.0} {y:.0} pos {:.3} {:.3} {:.3} bed {b:.3} {}\n", p.x, p.y, p.z,
                w.map_or("none".into(), |w| format!("dry {:?} level {:.3} depth {:.3} across {:.2} v {:.2}", w.dry, w.level, w.depth, w.across, w.velocity.length())));
        }}
    }
    std::fs::write("/tmp/geo.txt", out).unwrap();
}
