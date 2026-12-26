R='/home/user/workspace/repo/crates/og-env/src/river/channel.rs'; s=open(R).read()
a="        for (i, cell) in cells.iter_mut().enumerate() {\n            let most = (held_up"; assert a in s
s=s.replace(a,'''        let mode = std::env::var("DF_MODE").unwrap_or_default();
        for (i, cell) in cells.iter_mut().enumerate() {
            if mode == "none" { break; }
            let runs_at = |i: usize| if mode == "held" { river.depths[i] } else { runs_at(i) };
            let most = (held_up''')
s+='''
#[test]
fn diag_flow() {
    use super::Station;
    use std::collections::HashMap;
    let mut all: Vec<[f32; 6]> = Vec::new();
    for n in 0..5 {
        let text = std::fs::read_to_string(format!("/tmp/fw-dump/{n}.txt")).unwrap();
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
        let lips: Vec<usize> = river.falls().iter().map(|f| f.point).filter(|&l| river.outflow(l).is_some() || river.resolves(l)).collect();
        let at = all.len();
        all.resize(at + lips.len(), [0.0; 6]);
        for t in 1..=3600 {
            river.advance(1.0 / 60.0);
            for (k, &l) in lips.iter().enumerate() {
                let q = river.outflow(l).map_or(0.0, |o| o.0) / river.flows[l].unwrap();
                let r = &mut all[at + k];
                r[0] = r[0].max(q);
                for (j, when) in [60, 300, 900, 1800, 3600].into_iter().enumerate() { if t == when { r[j + 1] = q; } }
            }
        }
    }
    let mode = std::env::var("DF_MODE").unwrap_or_default();
    for (j, name) in ["peak", "1s", "5s", "15s", "30s", "60s"].into_iter().enumerate() {
        let mut v: Vec<f32> = all.iter().map(|r| r[j]).collect(); v.sort_by(f32::total_cmp);
        println!("FLOWDIAG {mode:5} {name:5} n {} min {:.2} p10 {:.2} median {:.2} p90 {:.2} max {:.2}", v.len(), v[0], v[v.len() / 10], v[v.len() / 2], v[v.len() * 9 / 10], v[v.len() - 1]);
    }
}
'''
open(R,'w').write(s)
