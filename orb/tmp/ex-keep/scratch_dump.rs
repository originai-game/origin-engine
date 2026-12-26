use og_core::glam::{Vec2, Vec3, Vec3Swizzles};
use og_env::river::{River, Station};
use std::collections::{BTreeMap, HashMap};


fn main() {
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
    eprintln!("made {:?} missed {} columns {}", t.elapsed(), missed.get(), r.columns().count());
    let (n, lip) = (st.len() - 1, 7);
    let mut pts = vec![];
    let (lo, hi) = r.bounds_xz();
    let mut p = lo;
    while p.y < hi.y {
        p.x = lo.x;
        while p.x < hi.x {
            for (reach, s) in [(0, 0..lip), (1, lip + 1..n)] {
                if r.on_reach(p, s).is_some() { pts.push((reach, p)); }
            }
            p.x += 0.05;
        }
        p.y += 0.05;
    }
    let (mut ticks, mut spent) = (0, 0.0);
    for until in [0, 60, 600, 1800, 3600] {
        let t = std::time::Instant::now();
        while ticks < until { r.advance(1. / 60.); ticks += 1; }
        spent += t.elapsed().as_secs_f64();
        eprintln!("T {} s, lip outflow {:?}, {:.3} ms/tick", until / 60, r.outflow(lip).map(|o| o.0), spent * 1e3 / f64::from(ticks.max(1)));
        let mut hash = 0xcbf29ce484222325u64;
        for v in r.columns().flatten() { hash = (hash ^ u64::from(v.to_bits())).wrapping_mul(0x100000001b3); }
        eprintln!("HASH {hash:x}");
        for (reach, segs, len) in [(0, 0..lip, 0.25), (1, lip + 1..n, 1.0)] {
            let start = along(&st, segs.start);
            let mut bins = BTreeMap::<i32, [f64; 6]>::new();
            for &(k, p) in &pts {
                if k != reach { continue }
                let Some(w) = r.on_reach(p, segs.clone()) else { continue };
                let b = bins.entry(((w.along - start) / len) as i32).or_default();
                b[0] += 1.;
                if w.dry.is_none() && w.depth > 0.005 {
                    b[1] += 1.;
                    b[2] += f64::from(w.level - course(&st, w.along));
                    b[3] += f64::from(w.depth);
                    b[4] += f64::from(w.velocity.dot(w.tangent) * w.depth) * 0.0025;
                    b[5] += f64::from(w.level);
                }
            }
            for (bin, b) in bins {
                eprintln!("R{reach} {bin:3} wet {:.2} over {:+.3} level {:+.3} depth {:.3} q {:.3}", b[1] / b[0], b[2] / b[1], b[5] / b[1], b[3] / b[1], b[4] / len);
            }
        }
    }
}
fn along(st: &[Station], to: usize) -> f64 {
    (0..to).map(|i| f64::from(st[i].at.xz().distance(st[i + 1].at.xz()))).sum()
}
fn course(st: &[Station], at: f64) -> f32 {
    let mut s = 0.0;
    for w in st.windows(2) {
        let d = f64::from(w[0].at.xz().distance(w[1].at.xz()));
        if s + d >= at { return w[0].at.y + (w[1].at.y - w[0].at.y) * ((at - s) / d) as f32; }
        s += d;
    }
    st[st.len() - 1].at.y
}
