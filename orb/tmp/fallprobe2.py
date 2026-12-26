p='crates/og-runtime/src/bind/terrain_water.rs';s=open(p).read()
a='    let made = Arc::new(TerrainWaters {'
assert s.count(a)==1
s=s.replace('    let rivers = water\n','    let rivers: Vec<(Arc<River>, f32)> = water\n',1)
s=s.replace(a,'''    for (k,(c,_)) in rivers.iter().enumerate() {
        let c: &Arc<River> = c;
        let falls = c.falls();
        eprintln!("RIVER {k} len {:.0} falls {}", c.length(), falls.len());
        for a in &falls { eprintln!("  drop {:.2} width {:.1} depth {:.2} lip {:.0},{:.1},{:.0} foot {:.1},{:.1},{:.1} to {:.2},{:.2}", a.lip.y-a.foot.y, a.width, a.depth, a.lip.x, a.lip.y, a.lip.z, a.foot.x, a.foot.y, a.foot.z, a.heading.x, a.heading.y); }
    }
'''+a)
open(p,'w').write(s)
