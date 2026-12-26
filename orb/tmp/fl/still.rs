
#[test]
fn scratch_still() {
    use super::Station;
    let stations = [0., 40.].map(|x| Station { at: Vec3::new(x, 0., 0.), width: 8., depth: 1., speed: 0., white: 0., flow: Some(0.) });
    let kinds: [(&str, &dyn Fn(Vec3) -> f32); 6] = [
        ("open", &|_| -1.),
        ("dam", &|p| if ((p.x - 16.13) * 0.955 + p.z * 0.296).abs() < 0.05 { 2. } else { -1. }),
        ("gap", &|p| if (p.x - 16.13).abs() < 0.05 && p.z.abs() > 0.8 { 2. } else { -1. }),
        ("sill", &|p| if (p.x - 16.13).abs() < 0.05 { -0.2 } else { -1. }),
        ("island", &|p| if (p.x - 18.).abs() < 5. && p.z.abs() < 0.12 { 2. } else { -1. }),
        ("rough", &|p| -1. + 0.9 * og_core::math::sin(3.1 * p.x) * og_core::math::sin(2.3 * p.z)),
    ];
    for (name, bed) in kinds {
        let mut river = River::over_bed(&stations, Some(bed)).unwrap();
        let c = &mut river.channels[0];
        let ends: Vec<usize> = c.inlet.iter().chain(&c.outlet).map(|e| e.0).collect();
        c.grid.set_fluid(ends);
        let tot = |r: &River| { let g = &r.channels[0].grid; r.columns().enumerate().fold((0f64, 0f64, 0f64, 0f32), |s, (i, c)| { let a = f64::from(g.area(i)); let q = Vec2::new(c[2], c[3]); (s.0 + f64::from(c[0] + c[1]) * a, s.1 + f64::from(q.x) * a, s.2 + f64::from(q.y) * a, s.3.max(q.length())) }) };
        let a = tot(&river);
        for _ in 0..3600 { river.advance(1. / 60.); }
        let still = tot(&river);
        // A push of known momentum, one tick on.
        river.apply_impulse(Vec2::new(12., 1.), Vec2::new(0.5, 0.2));
        let b = tot(&river);
        river.advance(1. / 60.);
        let d = tot(&river);
        eprintln!("STILL {name}: volume {:.4} drift {:.2e}, net momentum {:.2e} {:.2e}, fastest {:.2e} m2/s; push {:.4} {:.4}, after a tick {:.4} {:.4}", a.0, still.0 - a.0, still.1, still.2, still.3, b.1 - still.1, b.2 - still.2, d.1 - still.1, d.2 - still.2);
    }
}
