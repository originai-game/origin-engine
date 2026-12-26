p='/tmp/wl/crates/og-env/src/ocean.rs';s=open(p).read()
a='        let rest = Vec2::X * 1.9;\n'
assert a in s
s=s.replace(a,'''        for i in 0..40 { for t in 0..12 { let rest = Vec2::X * (0.5 + 0.1 * i as f32); let ph = Ocean::train_phase(&trains, t as f64 * 0.5);
            let w = sea.shoaling(shore.sample(rest), &trains, ph); let (s, c) = math::sin_cos(w.phase); let at = rest + w.inshore * (w.lean * c + w.skew * s);
            let there = sea.shoaling(shore.sample(at), &trains, ph).swash; if w.swash > 0.05 && there == 0.0 { println!("rest {} t {} swash {} at {}", rest.x, t as f32 * 0.5, w.swash, at.x); } } }
'''+a)
open(p,'w').write(s)
