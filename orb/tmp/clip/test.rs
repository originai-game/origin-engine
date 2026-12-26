
#[test]
fn scratch_clip() {
    use super::Station;
    use super::shallow::CLIP;
    fn run(name: &str, stations: &[Station], bed: &dyn Fn(Vec3) -> f32, kick: bool) {
        let _ = CLIP.take();
        let mut river = River::over_bed(stations, Some(bed)).unwrap();
        let made = CLIP.take();
        let sums = |r: &River| {
            let (mut w, mut debt, mut wet) = (0.0f64, 0.0f64, 0);
            for c in &r.channels { for (i, cell) in c.grid.cells.iter().enumerate() {
                if c.grid.owner(i) != i { continue; }
                let a = f64::from(c.grid.area(i));
                w += f64::from(cell.depth) * a; debt += f64::from((-c.grid.owed[i]).max(0.0)) * a;
                wet += usize::from(cell.depth > 0.0);
            } }
            (w, debt, wet)
        };
        let (start, first, _) = sums(&river);
        let mut worst = first;
        for t in 0..3600 {
            if kick && t % 60 == 0 { for k in 0..stations.len() - 1 { river.apply_impulse(stations[k].at.lerp(stations[k + 1].at, 0.5).xz(), Vec2::new(1.5, -1.0)); } }
            river.advance(1. / 60.);
            worst = worst.max(sums(&river).1);
        }
        let run = CLIP.take();
        let (end, debt, wet) = sums(&river);
        eprintln!("CLIP {name:28} water {start:9.3}->{end:9.3} m3 cells {wet:5} | making: {} times {:.3e} m3 ratio {:.3} | 60 s: {} of {} times {:.3e} m3 deepest {:.2e} m ratio {:.3} | debt most {worst:.3e} end {debt:.3e}", made.times, made.clipped, made.ratio, run.times, run.steps, run.clipped, run.deepest, run.ratio);
    }
    let noise = |x: f32, z: f32| {
        let h = |i: i32, j: i32| { let n = (i.wrapping_mul(374761393) ^ j.wrapping_mul(668265263)) as u32; let n = (n ^ (n >> 13)).wrapping_mul(1274126177); ((n ^ (n >> 16)) & 0xffff) as f32 / 65535. };
        let (i, j) = (x.floor(), z.floor()); let (u, v) = (x - i, z - j); let (u, v) = (u * u * (3. - 2. * u), v * v * (3. - 2. * v)); let (i, j) = (i as i32, j as i32);
        let a = h(i, j) + (h(i + 1, j) - h(i, j)) * u; let b = h(i, j + 1) + (h(i + 1, j + 1) - h(i, j + 1)) * u; a + (b - a) * v
    };
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let line = |way: Vec2, length: f32, slope: f32, width: f32, depth: f32, speed: f32| -> Vec<Station> { (0..=20).map(|i| { let along = length * i as f32 / 20.; let p = way * along; Station { at: Vec3::new(p.x, -slope * along, p.y), width, depth, speed, white: 0., flow: None } }).collect() };
    for kick in [false, true] {
        for (deg, way) in [(0, Vec2::X), (45, Vec2::new(half, half))] {
            for (width, depth, slope, speed) in [(1.5, 0.25, 0.01, 1.0), (2.0, 0.4, 0.05, 2.5), (3.0, 0.3, 0.12, 3.5)] {
                // Banks at 45 degrees and a flat bottom.
                let bed = |p: Vec3| { let off = way.perp_dot(p.xz()).abs(); -slope * way.dot(p.xz()) - (0.5 * width - off).clamp(-1., depth) };
                run(&format!("banks {deg} w{width} s{slope} k{}", kick as u8), &line(way, 40., slope, width, depth, speed), &bed, kick);
            }
            for (depth, slope, speed, tall) in [(0.15, 0.03, 1.2, 0.35), (0.08, 0.08, 1.5, 0.5), (0.4, 0.1, 3.0, 1.2)] {
                let bed = |p: Vec3| -slope * way.dot(p.xz()) - depth + tall * (noise(p.x * 1.3, p.z * 1.3) - 0.45).max(0.) * 2.;
                run(&format!("stones {deg} d{depth} s{slope} k{}", kick as u8), &line(way, 40., slope, 6., depth, speed), &bed, kick);
            }
        }
        for (deg, way) in [(0, Vec2::X), (45, Vec2::new(half, half))] {
            for (depth, speed) in [(0.2, 1.0), (0.8, 3.0)] {
                let st: Vec<Station> = [(0., 6.6), (6., 6.3), (12., 6.), (12.5, 0.), (30., -0.2)].map(|(d, y)| Station { at: Vec3::new(way.x * d, y, way.y * d), width: 5., depth, speed, white: 0., flow: None }).to_vec();
                let bed = |p: Vec3| { let d = way.dot(p.xz()); let off = way.perp_dot(p.xz()).abs(); let level = if d < 12.2 { 6.6 - 0.05 * d } else { -0.012 * (d - 12.5) }; level - (2.5 - off).clamp(-1., depth) + if d < 12.2 { 2. * depth * (noise(p.x * 1.7, p.z * 1.7) - 0.5).max(0.) * 2. } else { 0. } };
                run(&format!("lip {deg} d{depth} k{}", kick as u8), &st, &bed, kick);
            }
        }
    }
    // world-study's own river.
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
        for r in 0..12i32 { let mut best = (f32::MAX, 0.); for a in -r..=r { for b in -r..=r { if a.abs().max(b.abs()) != r { continue } if let Some(h) = map.get(&(x + a, y + b)) { let d = Vec2::new(a as f32, b as f32).length(); if d < best.0 { best = (d, *h) } } } } if best.0 < f32::MAX { return best.1 } }
        p.y
    };
    for kick in [false, true] { run(&format!("world-study k{}", kick as u8), &st, &bed, kick); }
}

#[test]
fn scratch_wild() {
    use super::Station;
    use super::shallow::CLIP;
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let way = Vec2::new(half, half);
    let (depth, slope) = (0.4f32, 0.05f32);
    let st: Vec<Station> = (0..=20).map(|i| { let along = 2. * i as f32; let p = way * along; Station { at: Vec3::new(p.x, -slope * along, p.y), width: 4., depth, speed: 2., white: 0., flow: None } }).collect();
    let bed = |p: Vec3| { let off = way.perp_dot(p.xz()).abs(); let stone = (p.x * 2.1).sin() * (p.z * 1.7).cos(); -slope * way.dot(p.xz()) - (2. - off).clamp(-1., depth) + (stone - 0.3).max(0.) };
    let made = River::over_bed(&st, Some(&bed)).unwrap();
    let mut seed = 7u64;
    let mut rnd = move || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 40) as f32 / 16777216. };
    for fast in [2.0f32, 5.0, 10.0] { for thin in [false, true] {
        let _ = CLIP.take();
        let (mut water, mut drift, mut debt) = (0.0f64, 0.0f64, 0.0f64);
        for _ in 0..200 {
            let mut r = made.clone();
            let g = &mut r.channels[0].grid;
            for i in 0..g.cells.len() { if g.owner(i) == i && g.accepts_impulse(i) {
                let h = depth * if thin && rnd() < 0.5 { 0.02 * rnd() } else { rnd() };
                g.cells[i].depth = h; g.cells[i].momentum = h * fast * rnd() * Vec2::from_angle(6.2832 * rnd());
            } }
            for j in 0..g.cells.len() { let k = g.owner(j); if k != j { g.cells[j] = g.cells[k]; } }
            let ends: Vec<usize> = (0..g.cells.len()).filter(|&i| r.channels[0].inlet.iter().chain(&r.channels[0].outlet).any(|e| e.0 == i)).collect();
            let g = &mut r.channels[0].grid; g.set_fluid(ends);
            let sum = |g: &Grid, owed: bool| -> f64 { (0..g.cells.len()).filter(|&i| g.owner(i) == i).map(|i| (f64::from(g.cells[i].depth) + if owed { f64::from(g.owed[i]) } else { 0. }) * f64::from(g.area(i))).sum() };
            let before = sum(g, true); water += before;
            g.step(1. / 60., 9.81);
            debt = debt.max((0..g.cells.len()).filter(|&i| g.owner(i) == i).map(|i| f64::from((-g.owed[i]).max(0.)) * f64::from(g.area(i))).sum::<f64>() / before);
            for _ in 0..120 { g.step(1. / 60., 9.81); }
            drift = drift.max((sum(g, true) - before).abs() / before);
        }
        eprintln!("WILD up to {fast} m/s thin {thin}: {:?} of water {water:.1}, owed after a tick at most {debt:.2e} of it, total with owed drifts {drift:.2e} in 2 s", CLIP.take());
    } }
}
