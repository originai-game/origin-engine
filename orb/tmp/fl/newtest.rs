/// Water dammed over its course's own level stands level against a bank that
/// is lower than it, and does not run down onto it.
#[test]
fn a_risen_pool_is_level_against_its_banks() {
    use super::Station;
    let stations = [0., 40.].map(|x| Station {
        at: Vec3::new(x, 0., 0.),
        width: 8.,
        depth: 1.,
        speed: 1.5,
        white: 0.,
        flow: None,
    });
    let bed = |p: Vec3| {
        if p.z > 2. {
            0.05
        } else if (p.x - 30.).abs() < 0.5 {
            0.1
        } else {
            -1.
        }
    };
    let mut river = River::over_bed(&stations, Some(&bed)).unwrap();
    for _ in 0..1800 {
        river.advance(1. / 60.);
    }
    for x in [15., 20., 25.] {
        let pool = river.at(Vec2::new(x, 0.)).unwrap().level;
        assert!(pool > 0.3, "{pool}");
        for k in 0..40 {
            let z = 1.5 + 0.05 * k as f32;
            let water = river.at(Vec2::new(x, z)).unwrap();
            assert!(
                water.dry.is_some() || (water.level - pool).abs() < 0.02,
                "{pool} at {x}, {z}: {water:?}"
            );
        }
    }
}
