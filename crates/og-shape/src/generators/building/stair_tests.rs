use super::stairs::*;
use super::*;

fn stairs(width: f64, depth: f64) -> (Straight, [DVec2; 4]) {
    let room = rect(DVec2::ZERO, DVec2::X, 8.0, depth);
    let st = Stairs {
        room: 0,
        width,
        riser: 0.2,
        tread: 0.25,
        open: false,
        spiral: None,
    };
    let mut fl = None;
    let take = &mut |s| fl.replace(s).is_none();
    straight(&st, [&room, &room], 0.1, [3.0, 6.0], &[], take).unwrap();
    (fl.unwrap(), room)
}

#[test]
fn stair_trim_stays_on_the_flight_in_both_directions() {
    let (mut fl, room) = stairs(0.95, 4.0);
    for _ in 0..2 {
        let mut acc = Acc::default();
        straight_trim(&mut acc, &fl, &room);
        assert_eq!(acc.collision, Mesh::default());
        assert_eq!(acc.walkable, Mesh::default());
        let run = fl.end().distance(fl.a);
        for label in ["stairs", "rail"] {
            for &[x, _, z] in &acc.parts[label].positions {
                let offset = DVec2::new(x as f64, -z as f64) - fl.a;
                let across = offset.dot(fl.side);
                assert!((-1e-6..=run + 1e-6).contains(&offset.dot(fl.e)));
                assert!((-1e-6..=fl.width + 1e-6).contains(&across));
                if label == "rail" {
                    assert!(across >= fl.width - RAIL_WIDTH - 1e-6);
                }
            }
        }
        let top = at(fl.end() + fl.side * fl.width, 6.0 + RAIL);
        assert!(
            acc.parts["rail"]
                .positions
                .contains(&top.as_vec3().to_array())
        );
        fl.a = fl.end();
        fl.e = -fl.e;
    }
}

#[test]
fn narrow_or_walled_stairs_keep_nosings_without_a_rail() {
    for (fl, room) in [stairs(PATH, 4.0), stairs(0.95, 1.06)] {
        let mut acc = Acc::default();
        straight_trim(&mut acc, &fl, &room);
        assert!(!acc.parts.contains_key("rail"));
        for j in 1..fl.steps {
            let y = fl.floor + j as f64 * fl.rise;
            assert!(acc.parts["stairs"].positions.iter().any(|p| {
                let h = p[1] as f64 - y;
                h > 0.0 && h < 0.01
            }));
        }
    }
}
