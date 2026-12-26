p='crates/og-runtime/src/bind/terrain_water.rs';s=open(p).read()
a='    let made = Arc::new(TerrainWaters {'
assert s.count(a)==1
s=s.replace('    let rivers = water\n','    let rivers: Vec<(Arc<River>, f32)> = water\n',1)
s=s.replace(a,'''    for (k,(c,_)) in rivers.iter().enumerate() {
        let c: &Arc<River> = c;
        let body = og_render::WaterBody { form: og_render::WaterForm::River(og_render::RiverForm { course: c.clone(), mist: 1.0 }), ..Default::default() };
        let f = og_render::fall_fluids(&body, Vec3::new(0.0,-9.81,0.0));
        let falls = c.falls();
        eprintln!("RIVER {k} len {:.0} falls {} fluids {}", c.length(), falls.len(), f.len());
        for (a,b) in falls.iter().zip(&f) { let v=b.visual.as_ref().unwrap(); eprintln!("  drop {:.2} width {:.1} depth {:.2} speed {:.2} at {:.0},{:.0},{:.0} max {} pool {} cell {:.3} rate {:.0}", a.lip.y-a.foot.y, a.width, a.depth, a.speed, a.lip.x, a.lip.y, a.lip.z, v.max_count, v.count, v.cell, v.emit_rate); }
    }
'''+a)
open(p,'w').write(s)
