f='crates/og-env/src/river/channel.rs'
s=open(f).read()
i=s.index("    #[test]\n    #[ignore]\n    fn sill()")
s=s[:i]+'''    #[test]
    #[ignore]
    fn real() {
        let text = std::fs::read_to_string(std::env::var("RD").unwrap()).unwrap();
        let mut stations = Vec::new();
        let mut beds = std::collections::HashMap::new();
        for line in text.lines() {
            let w: Vec<&str> = line.split_whitespace().collect();
            if w[0] == "S" {
                let v: Vec<f32> = w[1..].iter().map(|x| x.parse().unwrap()).collect();
                stations.push(Station { at: Vec3::new(v[0], v[1], v[2]), width: v[3], speed: v[4], white: v[5], depth: v[6], flow: (v[7] >= 0.).then_some(v[7]) });
            } else {
                let v: Vec<u32> = w[1..5].iter().map(|x| x.parse().unwrap()).collect();
                beds.insert([v[0], v[1], v[2]], f32::from_bits(v[3]));
            }
        }
        let missed = std::cell::Cell::new(0);
        let bed = |p: Vec3| *beds.get(&[p.x.to_bits(), p.y.to_bits(), p.z.to_bits()]).unwrap_or_else(|| { missed.set(missed.get() + 1); &-1e3 });
        let t = std::time::Instant::now();
        let mut r = River::over_bed(&stations, Some(&bed)).unwrap();
        println!("REAL built {:.1} ms missed {}", t.elapsed().as_secs_f64() * 1e3, missed.get());
        let t = std::time::Instant::now();
        for _ in 0..2400 { r.advance(1. / 60.); }
        println!("REAL tick {:.3} ms", t.elapsed().as_secs_f64() * 1e3 / 2400.);
        let mut q = vec![0f32; r.falls().len()];
        for _ in 0..600 { r.advance(1. / 60.); for (q, f) in q.iter_mut().zip(r.falls()) { *q += r.outflow(f.point).map_or(0., |o| o.0) / 600.; } }
        println!("REAL falls {q:?}");
        for i in 0..stations.len() - 1 {
            let (a, b) = (stations[i].at, stations[i + 1].at);
            let n = (b - a).xz().normalize_or_zero().perp();
            for k in -4..=4 {
                let p = a.xz().lerp(b.xz(), 0.5) + n * (k as f32 / 9. * stations[i].width);
                if let Some(w) = r.at(p) { println!("P {i} {k} {} {} {} {}", w.level, w.depth, w.velocity.x, w.velocity.y); }
            }
        }
    }
}
'''
open(f,'w').write(s)
