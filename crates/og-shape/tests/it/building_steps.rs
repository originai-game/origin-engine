//! A building's outdoor steps: what can walk the steps straight out can
//! walk the landing and the run along the facade.

use glam::DVec2;
use og_shape::generators::building::{
    Building, FacadePart, FacadeUse, Foundation, Ground, Level, OUTSIDE, Opening, RAIL, Roof,
    RoofKind, Sides, Size, Steps, Storey, build,
};

#[test]
fn a_landing_before_a_door_is_as_wide_clear_as_the_steps_straight_out() {
    let (door_width, margin) = (1.1, 0.3);
    let straight = door_width + 2.0 * margin;
    let building = Building {
        // Front edge along z = 0, the house behind it (z > 0).
        footprint: [[0.0, 0.0], [8.0, 0.0], [8.0, 8.0], [0.0, 8.0]]
            .map(DVec2::from_array)
            .to_vec(),
        // Two metres before the front: room for a landing, not for the
        // 1.5 m drop's steps straight out.
        plot: [[-4.0, -2.0], [12.0, -2.0], [12.0, 10.0], [-4.0, 10.0]]
            .map(DVec2::from_array)
            .to_vec(),
        faces: Vec::new(),
        joined: Vec::new(),
        seed: 1,
        form: og_core::form::Form::LIFE,
        ground: Some(Ground {
            spacing: DVec2::ONE,
            start: DVec2::splat(-10.0),
            columns: 30,
            rows: 30,
            heights: vec![0.0; 900],
        }),
        foundation: Foundation {
            level: Level::Lowest,
            height: 0.0,
            plinth: 1.5,
            depth: 0.5,
        },
        storeys: vec![Storey {
            height: 3.0,
            inset: 0.0,
            slab: 0.0,
            rooms: Vec::new(),
        }],
        wall: 0.3,
        stonework: None,
        openings: vec![Opening {
            width: door_width,
            height: 2.2,
            sill: 0.0,
            rise: 0.0,
            kind: 0,
            depth: 0.1,
            dressing: None,
        }],
        facades: vec![vec![
            FacadePart {
                size: Size::Fill,
                length: 1.0,
                opening: None,
            },
            FacadePart {
                size: Size::Abs,
                length: 2.0,
                opening: Some(0),
            },
            FacadePart {
                size: Size::Fill,
                length: 1.0,
                opening: None,
            },
        ]],
        uses: vec![FacadeUse {
            facade: 0,
            from: 0,
            to: 0,
            sides: Sides::Front,
        }],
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
        interior: None,
        steps: Steps {
            riser: 0.17,
            tread: 0.3,
            margin,
        },
        corner: None,
        courses: Vec::new(),
        quoins: None,
    };
    let built = build(&building).unwrap();
    let door = built
        .doors
        .iter()
        .find(|d| d.storey == 0 && d.rooms[1] == OUTSIDE)
        .expect("the front door");
    let steps = &built
        .parts
        .iter()
        .find(|(label, _)| label == "steps")
        .expect("steps before the raised door")
        .1;
    // The cheek walls' tops on the landing: the outer one's inner face
    // is the landing's clear width from the wall.
    let out = |p: &[f32; 3]| door.position.z - f64::from(p[2]);
    let top = built.floor + RAIL;
    let clear = steps
        .positions
        .iter()
        .filter(|p| (f64::from(p[1]) - top).abs() < 1e-4 && out(p) > 0.5)
        .map(out)
        .fold(f64::INFINITY, f64::min);
    assert!(
        (clear - straight).abs() < 1e-4,
        "the landing is {clear} m clear, the steps straight out {straight} m wide"
    );
    // The run along the facade leaves the landing: some step stands
    // beside the door's span, below the floor.
    assert!(steps.positions.iter().any(|p| {
        f64::from(p[1]) < built.floor - 0.1 && (f64::from(p[0]) - door.position.x).abs() > straight
    }));
}
