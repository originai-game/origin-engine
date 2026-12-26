# adds a log of every bed reading to River::over_bed
import sys
f=sys.argv[1]+'/crates/og-env/src/river.rs'; s=open(f).read()
k="""    pub fn over_bed(stations: &[Station], bed: Option<&dyn Fn(Vec3) -> f32>) -> Option<River> {
"""
assert s.count(k)==1
s=s.replace(k,k+"""        let log = std::cell::RefCell::new(std::env::var("OG_RIVER_DUMP").ok().map(|d| {
            static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            std::io::BufWriter::new(std::fs::File::create(format!("{d}/{n}.txt")).unwrap())
        }));
        let put = |line: String| {
            use std::io::Write;
            if let Some(f) = &mut *log.borrow_mut() { writeln!(f, "{line}").unwrap(); }
        };
        for s in stations {
            put(format!("S {} {} {} {} {} {} {} {}", s.at.x, s.at.y, s.at.z, s.width, s.speed, s.white, s.depth, s.flow.unwrap_or(-1.0)));
        }
        let read = |p: Vec3| {
            let h = bed.map_or(0.0, |bed| bed(p));
            put(format!("B {} {} {} {}", p.x.to_bits(), p.y.to_bits(), p.z.to_bits(), h.to_bits()));
            h
        };
        let bed: Option<&dyn Fn(Vec3) -> f32> = if bed.is_some() { Some(&read) } else { None };
""")
open(f,'w').write(s)
