//! A storey's rooms and the stairs that come up into it.

use glam::DVec2;
use og_shape::generators::building::{
    Building, FacadePart, FacadeUse, Foundation, Interior, Level, Opening, Roof, RoofKind, Sides,
    Size, Stairs, Steps, Storey, build,
};

/// Many rooms among many windows leave a wall between two few places: it may
/// meet a window, never stand in the way of who climbs the stairs.
#[test]
fn no_wall_between_rooms_stands_across_the_stairs() {
    let opening = |width, height, sill| Opening {
        width,
        height,
        sill,
        rise: 0.0,
        kind: 0,
        depth: 0.1,
        dressing: None,
    };
    let part = |length, opening| FacadePart {
        size: Size::Repeat,
        length,
        opening: Some(opening),
    };
    let mut built = 0;
    for seed in 0..24u64 {
        // Each its own shares.
        let share = |i: u64| 0.8 + 0.4 * ((seed * 7 + i * 5) % 11) as f64 / 10.0;
        let storey = |slab, rooms| Storey {
            height: 3.0,
            inset: 0.0,
            slab,
            rooms,
        };
        let building = Building {
            footprint: [[-7.0, 5.0], [7.0, 5.0], [7.0, -5.0], [-7.0, -5.0]]
                .map(DVec2::from_array)
                .to_vec(),
            plot: Vec::new(),
            faces: Vec::new(),
            joined: Vec::new(),
            seed,
            form: og_core::form::Form::LIFE,
            ground: None,
            foundation: Foundation {
                level: Level::Fixed,
                height: 0.0,
                plinth: 0.0,
                depth: 0.5,
            },
            storeys: vec![
                storey(0.0, vec![3.2 * share(0), 1.2 * share(1), 0.8 * share(2)]),
                storey(0.25, (3..10).map(share).collect()),
            ],
            wall: 0.35,
            stonework: None,
            openings: vec![opening(1.0, 1.3, 0.95), opening(1.0, 2.1, 0.0)],
            facades: vec![vec![part(3.0, 0)], vec![part(14.0, 1)]],
            uses: [(0, 1, Sides::All), (1, 0, Sides::Front)]
                .map(|(facade, to, sides)| FacadeUse {
                    facade,
                    from: 0,
                    to,
                    sides,
                })
                .to_vec(),
            roof: Roof {
                kind: RoofKind::Flat,
                angle: 0.0,
                upper: 0.0,
                rise: 0.0,
                overhang: 0.0,
                thickness: 0.2,
                parapet: 0.0,
                coping: 0.0,
                chimneys: None,
            },
            interior: Some(Interior {
                rooms: Vec::new(),
                partition: 0.14,
                door: 1,
                loops: 0.25,
                stairs: Some(Stairs {
                    room: 0,
                    width: 1.0,
                    riser: 0.19,
                    tread: 0.26,
                    open: false,
                    spiral: None,
                }),
                furnish: Vec::new(),
            }),
            steps: Steps {
                riser: 0.0,
                tread: 0.3,
                margin: 0.0,
            },
            corner: None,
            courses: Vec::new(),
            quoins: None,
        };
        let Ok(made) = build(&building) else {
            continue;
        };
        built += 1;
        let (_, stairs) = (made.parts.iter().find(|(l, _)| l == "stairs")).expect("stairs");
        // The steps from which a head is above the upper floor.
        let (lo, hi) = (stairs.positions.iter())
            .filter(|p| p[1] > 3.0 - 1.6)
            .map(|p| DVec2::new(p[0].into(), p[2].into()))
            .fold((DVec2::MAX, DVec2::MIN), |(a, b), p| (a.min(p), b.max(p)));
        for r in made.rooms.iter().filter(|r| r.storey == 1) {
            for (i, a) in r.polygon.iter().enumerate() {
                let b = r.polygon[(i + 1) % r.polygon.len()];
                let (min, max) = (a.min(b), a.max(b));
                let across = max.cmpgt(lo + 0.1).all() && min.cmplt(hi - 0.1).all();
                assert!(
                    !across,
                    "seed {seed}: room {}'s wall {a} to {b} crosses the stairs {lo} to {hi}",
                    r.room
                );
            }
        }
    }
    assert!(built >= 12, "only {built} of 24 were built");
}
