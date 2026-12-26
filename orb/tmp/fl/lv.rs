
#[test]
fn scratch_levels() {
    use std::collections::HashMap;
    let text = std::fs::read_to_string("/tmp/rd-a/0.txt").unwrap();
    let mut st = vec![];
    let mut bed: HashMap<[u32; 3], f32> = Default::default();
    let mut pts: Vec<Vec3> = vec![];
    for l in text.lines() {
        let mut w = l.split_whitespace();
        if w.next().unwrap() == "S" {
            let v: Vec<f32> = w.map(|x| x.parse().unwrap()).collect();
            st.push(Station { at: Vec3::new(v[0], v[1], v[2]), width: v[3], speed: v[4], white: v[5], depth: v[6], flow: (v[7] >= 0.0).then_some(v[7]) });
        } else {
            let v: Vec<u32> = w.map(|x| x.parse().unwrap()).collect();
            let [x, z, h] = [v[0], v[2], v[3]].map(f32::from_bits);
            bed.insert([v[0], v[1], v[2]], h); pts.push(Vec3::new(x, h, z));
        }
    }
    let read = |p: Vec3| bed.get(&[p.x.to_bits(), p.y.to_bits(), p.z.to_bits()]).copied().unwrap_or(p.y);
    let mut r = River::over_bed(&st, Some(&read)).unwrap();
    eprintln!("FALLS {:?}", r.falls());
    let mut t = 0;
    for until in [0, 276, 1200] {
        while t < until { r.advance(1. / 60.); t += 1; }
        for what in ["level", "ground", "speed"] {
            eprintln!("T {until} {what} x from 116.4 by 0.3");
            for j in 0..20 {
                let z = -6.2 + 0.3 * j as f32;
                eprint!("{z:5.1}|");
                for i in 0..20 {
                    let p = Vec2::new(116.4 + 0.3 * i as f32, z);
                    let g = pts.iter().min_by(|a, b| a.xz().distance_squared(p).total_cmp(&b.xz().distance_squared(p))).unwrap();
                    match (what, r.on_reach(p, 8..60)) {
                        ("ground", _) => eprint!(" {:5.2}", g.y),
                        (_, None) => eprint!("     -"),
                        ("level", Some(w)) => eprint!(" {:4.2}{}", w.level, if w.dry.is_some() { "d" } else { " " }),
                        (_, Some(w)) => eprint!(" {:5.2}", w.velocity.length()),
                    }
                }
                eprintln!();
            }
        }
    }
}
