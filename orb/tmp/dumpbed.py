p='/home/user/workspace/repo/crates/og-env/src/river.rs'; s=open(p).read()
a="    pub fn over_bed(stations: &[Station], bed: Option<&dyn Fn(Vec3) -> f32>) -> Option<River> {\n"
assert a in s
s=s.replace(a,a+'''        if let (Some(dir), Some(bed)) = (std::env::var_os("RIVER_DUMP"), bed) {
            use std::io::Write;
            static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if n < 8 {
                let dir = std::path::Path::new(&dir).to_path_buf();
                let mut out = std::io::BufWriter::new(std::fs::File::create(dir.join(format!("{n}.txt"))).unwrap());
                let mut cells = std::collections::BTreeMap::new();
                for s in stations {
                    writeln!(out, "S {} {} {} {} {} {} {} {}", s.at.x, s.at.y, s.at.z, s.width, s.speed, s.white, s.depth, s.flow.unwrap_or(-1.0)).unwrap();
                }
                for w in stations.windows(2) {
                    let (a, b) = (w[0].at.xz(), w[1].at.xz());
                    let near = a.distance(Vec2::new(-472.0, 240.0)) < 90.0;
                    let r = if near { 45.0 } else { w[0].width.max(w[1].width) + 4.0 };
                    let lo = ((a.min(b) - r) * 4.0).floor().as_ivec2();
                    let hi = ((a.max(b) + r) * 4.0).ceil().as_ivec2();
                    for z in lo.y..=hi.y { for x in lo.x..=hi.x {
                        cells.entry((x, z)).or_insert_with(|| bed(Vec3::new(x as f32 * 0.25, w[0].at.y, z as f32 * 0.25)));
                    } }
                }
                let mut out = std::io::BufWriter::new(std::fs::File::create(dir.join(format!("{n}.bin"))).unwrap());
                for ((x, z), y) in cells { out.write_all(&x.to_le_bytes()).unwrap(); out.write_all(&z.to_le_bytes()).unwrap(); out.write_all(&y.to_le_bytes()).unwrap(); }
            }
        }
''',1)
open(p,'w').write(s)
