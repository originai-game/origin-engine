r='/home/user/workspace/repo/crates/og-env/src/river/'
s=open(r+'channel.rs').read()
def rep(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a)
    s=s.replace(a,b)
i=s.index('        // SCRATCH window\n'); j=s.index('        grid.set_drag(|i| {\n',i)
s=s[:i]+'''        // Over a few stretches together: what one end of a stretch takes too
        // much of the next has too little of, most where the cells change size.
        let balance: Vec<[f32; 2]> = (0..count)
            .map(|k| {
                let near = k.saturating_sub(SHARED)..(k + SHARED + 1).min(count);
                near.fold([0.0; 2], |sum, j| {
                    let share = (SHARED + 1 - k.abs_diff(j)) as f32;
                    [0, 1].map(|n| sum[n] + share * balance[j][n])
                })
            })
            .collect();
'''+s[j:]
rep('const DRAG: [f32; 2] = [0.003, 1.0];\n','''const DRAG: [f32; 2] = [0.003, 1.0];

/// The stretches either side that a stretch's drag is found together with.
const SHARED: usize = 2;
''')
rep('''    #[test]
    fn scratch_angles() {''','''    #[test]
    fn scratch_still() {
        for rocks in [false, true] {
            for degrees in [0.0f32, 15., 30., 45.] {
                let turn = Vec2::from_angle(degrees.to_radians());
                let st: Vec<Station> = (0..=40).map(|i| {
                    let p = turn.rotate(Vec2::new(6. * i as f32, 0.));
                    Station { at: Vec3::new(p.x, 5., p.y), width: 8., speed: 0., white: 0., depth: 0.84, flow: None }
                }).collect();
                let bed = |p: Vec3| {
                    let q = (-turn.perp()).perp_dot(p.xz());
                    let along = turn.dot(p.xz());
                    let off = turn.perp_dot(p.xz()) / 4.;
                    let _ = q;
                    let rock = if rocks { 1.2 * ((along * 0.9).sin() * (off * 4.4 + 0.4 * along).sin() - 0.4).max(0.) } else { 0. };
                    5. - 0.84 * (1. - off * off) + rock + 0.1 * (along * 0.2).sin()
                };
                let mut r = River::over_bed(&st, Some(&bed)).unwrap();
                let state = |r: &River| {
                    let c = &r.channels[0];
                    let (mut v, mut u, mut lo, mut hi) = (0.0f64, 0.0f32, f32::MAX, f32::MIN);
                    for i in 0..c.mesh.len() {
                        if c.grid.accepts_impulse(i) {
                            let cell = c.grid.cells[i];
                            v += f64::from(cell.depth) * f64::from(c.grid.area(i));
                            u = u.max(cell.velocity().length());
                            lo = lo.min(cell.bed + cell.depth);
                            hi = hi.max(cell.bed + cell.depth);
                        }
                    }
                    (v, u, lo, hi)
                };
                for _ in 0..3600 { r.advance(1. / 60.); }
                let calm = state(&r);
                // Closed at both ends, then stirred.
                let c = &mut r.channels[0];
                c.grid.set_fluid(c.inlet.iter().map(|x| x.0).chain(c.outlet.iter().map(|x| x.0)).collect::<Vec<_>>());
                let before = state(&r);
                for k in 1..8 {
                    r.apply_impulse(turn.rotate(Vec2::new(30. * k as f32, 0.5)), Vec2::new(6., 4.));
                }
                let mut fastest = 0.0f32;
                for _ in 0..3600 { r.advance(1. / 60.); fastest = fastest.max(state(&r).1); }
                let after = state(&r);
                eprintln!("STILL rocks {rocks} {degrees}: 60 s calm speed {:.2e} levels {:.2e}..{:.2e} | stirred to {fastest:.2} m/s, volume {:.4} -> {:.4} ({:+.2e})", calm.1, calm.2, calm.3, before.0, after.0, after.0 / before.0 - 1.);
            }
        }
    }
    #[test]
    fn scratch_rocks() {
        let st = long(800., [2.5, 12.], 6., 25.);
        go("800 m 2.5-12", &st);
    }
    #[test]
    fn scratch_angles() {''')
open(r+'channel.rs','w').write(s)
