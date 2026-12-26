r='/home/user/workspace/repo/crates/og-render/src/systems/water/'
p=r+'fall/mod.rs'; s=open(p).read()
s+='''
#[cfg(test)]
pub(crate) fn diag_curtains(course: &River) -> (Vec<glam::Vec3>, Vec<u32>) {
    let jets: Vec<Jet> = course.falls().into_iter().map(Jet::new).collect();
    let (v, i, _) = curtain::curtains(&jets);
    (v.iter().map(|v| glam::Vec3::from(v.position)).collect(), i)
}
'''
open(p,'w').write(s)
p=r+'river.rs'; s=open(p).read()
s+='''
#[test]
fn diag_view() {
    use og_env::river::Station;
    use std::collections::HashMap;
    let seconds: f32 = std::env::var("DV_T").map_or(13.6, |s| s.parse().unwrap());
    let cams: Vec<Vec<f32>> = std::fs::read_to_string("/tmp/fw-dump/cams.txt").unwrap().lines()
        .map(|l| l.split_whitespace().map(|x| x.parse().unwrap()).collect()).collect();
    // kind 0 ground, 1 body, 2 skirt, 3 curtain
    let mut tris: Vec<([Vec3; 3], u8)> = Vec::new();
    for n in 0..5 {
        let Ok(text) = std::fs::read_to_string(format!("/tmp/fw-dump/{n}.txt")) else { continue };
        let stations: Vec<Station> = text.lines().map(|l| {
            let v: Vec<f32> = l[2..].split_whitespace().map(|x| x.parse().unwrap()).collect();
            Station { at: Vec3::new(v[0], v[1], v[2]), width: v[3], speed: v[4], white: v[5], depth: v[6], flow: (v[7] >= 0.0).then_some(v[7]) }
        }).collect();
        let raw = std::fs::read(format!("/tmp/fw-dump/{n}.bin")).unwrap();
        let cells: HashMap<(i32, i32), f32> = raw.as_chunks::<12>().0.iter().map(|c| {
            let w = |k: usize| <[u8; 4]>::try_from(&c[k..k + 4]).unwrap();
            ((i32::from_le_bytes(w(0)), i32::from_le_bytes(w(4))), f32::from_le_bytes(w(8)))
        }).collect();
        let bed = |p: Vec3| {
            let q = p.xz() * 4.0; let f = q.floor(); let t = q - f; let i = f.as_ivec2();
            let h = |x: i32, z: i32| cells.get(&(i.x + x, i.y + z)).copied();
            match (h(0, 0), h(1, 0), h(0, 1), h(1, 1)) {
                (Some(a), Some(b), Some(c), Some(d)) => (a + (b - a) * t.x) * (1. - t.y) + (c + (d - c) * t.x) * t.y,
                _ => p.y,
            }
        };
        let mut river = River::over_bed(&stations, Some(&bed)).unwrap();
        for _ in 0..(seconds * 60.0) as usize { river.advance(1.0 / 60.0); }
        let near = |p: Vec3| p.xz().distance(Vec2::new(-472., 240.)) < 85.0;
        for (&(x, z), &a) in &cells {
            let g = |x: i32, z: i32| cells.get(&(x, z)).map(|&y| Vec3::new(x as f32 * 0.25, y, z as f32 * 0.25));
            let a = Vec3::new(x as f32 * 0.25, a, z as f32 * 0.25);
            if !near(a) { continue }
            if let (Some(b), Some(c), Some(d)) = (g(x + 1, z), g(x, z + 1), g(x + 1, z + 1)) {
                tris.push(([a, b, c], 0)); tris.push(([b, d, c], 0));
            }
        }
        let mut sweep = sweep(&river, Course::of(&river, &[]));
        let made = ribbon(&river, &mut sweep);
        for t in sweep.indices.as_chunks::<3>().0 {
            let v = t.map(|i| Vec3::from(made.vertices[i as usize].position));
            if !near(v[0]) { continue }
            let skirt = t.iter().any(|i| { let k = *i as usize % SECTION; k == 0 || k == SECTION - 1 });
            tris.push((v, if skirt { 2 } else { 1 }));
        }
        let (v, i) = super::fall::diag_curtains(&river);
        for t in i.as_chunks::<3>().0 {
            let v = t.map(|i| v[i as usize]);
            if near(v[0]) { tris.push((v, 3)); }
        }
        for f in river.falls() {
            if near(f.lip) {
                let a = river.outflow(f.point);
                println!("river {n} fall {} lip {:?} foot {:?} w {:.2} d {:.2} v {:.2} heading {:?} brink_run {:.2} out {:?}", f.point, f.lip, f.foot, f.width, f.depth, f.speed, f.heading, super::fall::brink_run(&f), a.map(|a| a.0));
                let up = (river.points()[f.point].xz() - river.points()[f.point - 1].xz()).normalize();
                for d in [12., 8., 5., 3., 2., 1., 0.5, 0.1f32, -0.3, -1., -2., -4., -8.] {
                    let p = f.lip.xz() - up * d;
                    let w = river.on_reach(p, 0..f.point);
                    let b = river.on_reach(p, f.point + 1..river.points().len() - 1);
                    println!("   up {d:5.1} ground {:.2} above {:?} below {:?}", bed(Vec3::new(p.x, 0., p.y)), w.map(|w| (w.level, w.depth, w.dry)), b.map(|w| (w.level, w.depth, w.dry)));
                }
            }
        }
    }
    let (w, h) = (1920usize, 1080usize);
    for (n, c) in cams.iter().enumerate() {
        let eye = Vec3::new(c[0], c[1], c[2]);
        let fw = (Vec3::new(c[3], c[4], c[5]) - eye).normalize(); let rt = fw.cross(Vec3::new(c[6], c[7], c[8])).normalize(); let up = rt.cross(fw); let ta = 25f32.to_radians().tan();
        let mut depth = vec![2.0f32; w * h];
        let mut rgb = vec![[120u8, 150, 200]; w * h];
        for (t, kind) in &tris {
            let q = t.map(|p| { let d = p - eye; let z = d.dot(fw); glam::Vec4::new(d.dot(rt) / (ta * w as f32 / h as f32), d.dot(up) / ta, z - 0.5, z) });
            if q.iter().any(|q| q.w < 0.5) { continue }
            let s = q.map(|q| Vec3::new((q.x / q.w + 1.) * 0.5 * w as f32, (1. - q.y / q.w) * 0.5 * h as f32, q.z / q.w));
            let area = (s[1] - s[0]).xy().perp_dot((s[2] - s[0]).xy());
            if area.abs() < 1e-6 { continue }
            let lo = s[0].min(s[1]).min(s[2]).max(Vec3::ZERO); let hi = s[0].max(s[1]).max(s[2]);
            let normal = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or(Vec3::Y);
            let l = 0.35 + 0.65 * normal.dot(Vec3::new(0.4, 0.8, 0.45)).abs().min(1.0);
            let base = [[150., 130., 90.], [40., 110., 230.], [230., 50., 200.], [240., 240., 60.]][*kind as usize];
            for y in lo.y as usize..=(hi.y as usize).min(h - 1) { for x in lo.x as usize..=(hi.x as usize).min(w - 1) {
                if hi.x < 0. || hi.y < 0. { continue }
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let e = |a: Vec3, b: Vec3| (b - a).xy().perp_dot(p - a.xy()) / area;
                let (a, b, c) = (e(s[1], s[2]), e(s[2], s[0]), e(s[0], s[1]));
                if a < 0. || b < 0. || c < 0. { continue }
                let z = a * s[0].z + b * s[1].z + c * s[2].z;
                if z < depth[y * w + x] { depth[y * w + x] = z; rgb[y * w + x] = base.map(|v: f32| (v * l) as u8); }
            } }
        }
        let mut out = format!("P6 {w} {h} 255\\n").into_bytes();
        out.extend(rgb.as_flattened());
        std::fs::write(format!("/tmp/fw-dump/view{n}.ppm"), out).unwrap();
    }
}
'''
open(p,'w').write(s)
p=r+'fall/fluid.rs'; s=open(p).read()
s+='''
#[test]
fn diag_work() {
    use og_env::river::Station;
    let mut all = Vec::new();
    for (tag, path) in [("ws", "/tmp/river-dump/0.txt"), ("fw0", "/tmp/fw-dump/0.txt"), ("fw1", "/tmp/fw-dump/1.txt"), ("fw2", "/tmp/fw-dump/2.txt"), ("fw3", "/tmp/fw-dump/3.txt"), ("fw4", "/tmp/fw-dump/4.txt")] {
        let Ok(text) = std::fs::read_to_string(path) else { continue };
        let stations: Vec<Station> = text.lines().filter(|l| l.starts_with("S ")).map(|l| {
            let v: Vec<f32> = l[2..].split_whitespace().map(|x| x.parse().unwrap()).collect();
            Station { at: Vec3::new(v[0], v[1], v[2]), width: v[3], speed: v[4], white: v[5], depth: v[6], flow: v.get(7).copied().filter(|q| *q >= 0.0) }
        }).collect();
        let river = River::stations(&stations).unwrap();
        for f in river.falls() {
            let jet = Jet::new(f);
            let Some(s) = shape(&jet, &river, Vec3::NEG_Y * 9.81) else { continue };
            let g = Grid::of(&s.fluid, 1.0 / 60.0);
            println!("WORK {tag} {} at {:.0} {:.0} w {:.2} drop {:.2} q {:.2} brink {:.3} cell {:.3} want {:.3} n {} dims {:?} sub {} work {:.3e} max {}", f.point, f.lip.x, f.lip.z, f.width, f.drop(), jet.q, jet.brink, g.cell, (jet.brink / BRINK_CELLS).clamp(CELL[0], CELL[1]), g.n, g.dims, g.substeps, s.work, s.fluid.max_count);
            all.push((tag, f.lip, s.work, f.drop().max(f.width), s.fluid.cell));
        }
    }
    for eye in [Vec3::new(622., 90.5, -187.), Vec3::new(-425., 200.5, 300.), Vec3::new(700., 39., -184.)] {
        let mut v: Vec<_> = all.iter().filter(|a| a.0 != "ws").collect();
        v.sort_by(|a, b| (b.3 / eye.distance(b.1).max(1.)).total_cmp(&(a.3 / eye.distance(a.1).max(1.))));
        println!("EYE {eye:?}");
        for a in v.iter().take(12) { println!("   dist {:.0} size {:.1} looks {:.2} work {:.2e} cell {:.3}", eye.distance(a.1), a.3, a.3 / eye.distance(a.1).max(1.), a.2, a.4); }
    }
}
'''
open(p,'w').write(s)
