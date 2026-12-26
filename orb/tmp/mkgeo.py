import re
s=open('/tmp/scratch_ribbon.rs').read()
s=s.replace('scratch_ribbon','scratch_geo')
i=s.index('    let mut sweep = sweep(')
s=s[:i]+'''    let mut sweep = sweep(&r, Course::of(&r, true));
    for _ in 0..228 { r.advance(1. / 60.); }
    let m = ribbon(&r, &mut sweep);
    let eye = Vec3::new(119.6, 1.78, 2.4);
    let f = (Vec3::new(119.94773, 1.5122787, 1.501441) - eye).normalize();
    let right = f.cross(Vec3::new(0.0966222, 0.9634966, -0.2496775)).normalize();
    let up = right.cross(f);
    let t = (25.5f32).to_radians().tan();
    let surface = r.surface();
    let mut out = String::new();
    for reach in &sweep.reaches {
        for row in reach.rows.clone() { for k in 0..SECTION {
            let i = reach.base + (row - reach.rows.start) * SECTION + k;
            let p = Vec3::from(m.vertices[i].position);
            let d = p - eye;
            let z = d.dot(f);
            if z < 0.1 { continue }
            let x = 960. + 540. * d.dot(right) / z / t;
            let y = 540. - 540. * d.dot(up) / z / t;
            let w = sweep.spots[i].as_ref().map(|s| surface.at(&s.at));
            let b = bed(p);
            out += &format!("{row} {k} px {x:.0} {y:.0} pos {:.3} {:.3} {:.3} bed {b:.3} {}\\n", p.x, p.y, p.z,
                w.map_or("none".into(), |w| format!("dry {:?} level {:.3} depth {:.3} across {:.2} v {:.2}", w.dry, w.level, w.depth, w.across, w.velocity.length())));
        }}
    }
    std::fs::write("/tmp/geo.txt", out).unwrap();
}
'''
open('/tmp/scratch_geo.rs','w').write(s)
