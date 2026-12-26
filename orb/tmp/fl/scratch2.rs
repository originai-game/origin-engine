
#[test]
fn scratch_ribbon() {
    use og_env::river::Station;
    use std::collections::HashMap;
    for file in std::env::var("RD").unwrap().split(',') {
    let text = std::fs::read_to_string(file).unwrap();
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
    let missed = std::cell::Cell::new(0);
    let near = |p: Vec2| pts.iter().min_by(|a, b| a.xz().distance_squared(p).total_cmp(&b.xz().distance_squared(p))).map(|q| (q.y, q.xz().distance(p))).unwrap();
    let read = |p: Vec3| bed.get(&[p.x.to_bits(), p.y.to_bits(), p.z.to_bits()]).copied().unwrap_or_else(|| { missed.set(missed.get() + 1); p.y });
    let mut r = River::over_bed(&st, Some(&read)).unwrap();
    let lips: Vec<usize> = r.falls().iter().map(|f| f.point).collect();
    eprintln!("FILE {file} missed {} of {} stations {} lips {lips:?}", missed.get(), bed.len(), st.len());
    let mut sweep = sweep(&r, Course::of(&r, &lips));
    for _ in 0..276 { r.advance(1. / 60.); }
    let m = ribbon(&r, &mut sweep);
    let surface = r.surface();
    let y0 = st[0].at.y;
    let shown = std::env::var("ROWS").map_or(22, |r| r.parse().unwrap());
    for row in 0..shown {
        let c = sweep.course.points[row];
        eprint!("{row:3} {:7.2} {:6.2}|", c.x, c.z);
        for k in 0..SECTION {
            let s = sweep.spots[row * SECTION + k].as_ref();
            let w = s.map(|s| surface.at(&s.at));
            let mark = match (w, s) { (Some(w), Some(s)) if w.dry.is_some() => if w.dry.unwrap() >= s.at.course.level { 'W' } else { 'd' }, (None, _) => '-', _ => ' ' };
            eprint!("{:5.2}{mark}", m.vertices[row * SECTION + k].position[1] - y0);
        }
        eprint!("\n         ground   |");
        for k in 0..SECTION { let v = Vec3::from(m.vertices[row * SECTION + k].position); let (h, d) = near(v.xz()); eprint!("{:5.2}{}", h - y0, if d > 0.15 { '?' } else { ' ' }); }
        eprintln!();
    }
    for row in 3..11 { for k in [2usize, 9, 15] { let v = &m.vertices[row * SECTION + k]; let f = m.flow[row * ACROSS as usize + k - 1].map(og_core::half::f16_to_f32);
        eprintln!("N {row} {k} at {:.3?} n {:.3?} uv {:.5?} flow {:.3?}", v.position, v.normal, v.uv, f); } }
    for row in 0..22 { for k in 0..5 { let i = row * SECTION + k; let v = m.vertices[i].position; let w = sweep.spots[i].as_ref().map(|s| surface.at(&s.at));
        let b = sweep.ground[i].map(|g| g - y0);
        eprintln!("V {row} {k} {} {} {} {:.2},beside={},dry={} {}", v[0], v[1], v[2], near(Vec2::new(v[0], v[2])).0 - y0, b.map_or("-".to_string(), |g| format!("{g:.2}")), w.and_then(|w| w.dry).map_or("-".to_string(), |g| format!("{:.2}", g - y0)), match w { None => "none", Some(w) if w.dry.is_some() => "dry", _ => "wet" }); } }
    let up = |t: &[u32]| { let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(m.vertices[i as usize].position)); (b - a).cross(c - a).y };
    let folds: Vec<_> = sweep.indices.chunks(3).filter(|t| up(t) < -1e-6).map(|t| (t[0] as usize / SECTION, t[0] as usize % SECTION, up(t))).collect();
    eprintln!("FOLDS {} of {}: {:.4?}", folds.len(), sweep.indices.len() / 3, &folds[..folds.len().min(30)]);
    // Steep strips: neighbours across a row over 0.2 m apart in height where the lower one's ground lies under the higher.
    let (mut n, mut cliffs) = (0, vec![]);
    for (row, v) in m.vertices.as_chunks::<SECTION>().0.iter().enumerate() {
        for k in 1..SECTION - 2 {
            let [a, b] = [k, k + 1].map(|k| Vec3::from(v[k].position));
            n += 1;
            let (hi, lo) = if a.y > b.y { (a, b) } else { (b, a) };
            if hi.y - lo.y > 0.15 && (hi.y - lo.y) > 0.7 * hi.xz().distance(lo.xz()) { cliffs.push((row, k, hi.y - lo.y, near(lo.xz()).0 - lo.y)); }
        }
    }
    eprintln!("CLIFFS {} of {n}: {:.2?}", cliffs.len(), &cliffs[..cliffs.len().min(40)]);
    }
}
