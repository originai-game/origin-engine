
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
                flow: Some(v[3]*v[4]*v[6]*2./3.),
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
    let mut r = River::over_bed(&st, Some(&bed)).unwrap();
    let mut sweep = sweep(&r, Course::of(&r, &[7]));
    for tick in 0..2400 { r.advance(1. / 60.);
        if tick % 300 != 299 { continue }
        let mut c: Vec<_> = r.columns().enumerate().map(|(i, c)| (c, i)).collect();
        c.sort_by(|a, b| (b.0[0]+b.0[1]).total_cmp(&(a.0[0]+a.0[1])));
        eprintln!("TICK {tick} {:?}", &c[..4]);
    }
    let m = ribbon(&r, &mut sweep);
    let surface = r.surface();
    for row in 0..HEAD + 10 {
        let c = sweep.course.points[row];
        eprint!("{row:3} z {:6.2} |", c.z);
        for k in 0..SECTION {
            let v = &m.vertices[row * SECTION + k];
            let w = sweep.spots[row * SECTION + k].as_ref().map(|s| surface.at(&s.at));
            let mark = match w { None => '-', Some(w) if w.dry.is_some() => 'd', _ => ' ' };
            eprint!("{:5.2}{mark}", v.position[1] - 6.59);
        }
        eprintln!();
        eprint!("   ground    |");
        for k in 0..SECTION {
            let v = &m.vertices[row * SECTION + k];
            eprint!("{:5.2} ", bed(Vec3::from(v.position).with_y(6.5)) - 6.59);
        }
        eprintln!();
    }
    for row in 6..10 { for k in 1..6 {
        let p = Vec3::from(m.vertices[row * SECTION + k].position);
        match sweep.spots[row * SECTION + k].as_ref() { None => eprintln!("D {row} {k} {:.3} {:.3} none beside {:?}", p.x, p.z, sweep.ground[row * SECTION + k].map(|g| g - 6.59)),
          Some(s) => { let w = surface.at(&s.at); eprintln!("D {row} {k} {:.3} {:.3} level {:.3} depth {:.3} dry {:?} {:?}", p.x, p.z, w.level - 6.59, w.depth, w.dry.map(|g| g - 6.59), s.at) } } } }
    for i in 0..6 { eprintln!("S {:?} w {}", st[i].at, st[i].width); }
}
