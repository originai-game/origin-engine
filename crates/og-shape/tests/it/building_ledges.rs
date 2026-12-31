//! What a building's ledges shed down its walls, in the walls' vertex alpha,
//! and the chimneys on its ridges.

use glam::{DVec2, Vec3};
use og_shape::generators::building::{
    Building, Chimneys, Dressing, FacadePart, FacadeUse, Fill, Foundation, Level, Opening, Roof,
    RoofKind, Sides, Size, Steps, Storey, Trim, build,
};

/// A gabled house 12 m long and 6 deep, its front along z = 0, one window in
/// the middle of it.
fn house() -> Building {
    let sill = Trim {
        height: 0.1,
        projection: 0.1,
        overhang: 0.1,
    };
    let fill = |opening| FacadePart {
        size: Size::Fill,
        length: 1.0,
        opening,
    };
    Building {
        // The front along z = 0, longer than the sides: gables at x = 0, 12.
        footprint: [[0.0, 0.0], [12.0, 0.0], [12.0, 6.0], [0.0, 6.0]]
            .map(DVec2::from_array)
            .to_vec(),
        plot: vec![],
        faces: Vec::new(),
        joined: Vec::new(),
        seed: 1,
        form: og_core::form::Form::LIFE,
        ground: None,
        foundation: Foundation {
            level: Level::Fixed,
            height: 0.0,
            plinth: 0.0,
            depth: 0.5,
        },
        storeys: vec![Storey {
            height: 5.0,
            inset: 0.0,
            slab: 0.0,
            rooms: Vec::new(),
        }],
        wall: 0.3,
        stonework: None,
        openings: vec![Opening {
            width: 1.0,
            height: 1.0,
            sill: 2.0,
            rise: 0.0,
            kind: 0,
            depth: 0.1,
            dressing: Some(Dressing {
                frame: 0.05,
                frame_depth: 0.05,
                inset: 0.1,
                fill: Fill::Glass,
                leaf: Default::default(),
                bars: [0, 0],
                bar: 0.0,
                sill: Some(sill),
                lintel: None,
                canopy: None,
            }),
        }],
        facades: vec![vec![fill(Some(0))]],
        uses: vec![FacadeUse {
            facade: 0,
            from: 0,
            to: 0,
            sides: Sides::Front,
        }],
        roof: Roof {
            kind: RoofKind::Gable,
            angle: 40.0,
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
            riser: 0.0,
            tread: 0.0,
            margin: 0.0,
        },
        corner: None,
        courses: vec![],
        quoins: None,
    }
}

/// Water runs down from a sill, most from its ends, and from the eaves, not
/// from a gable's verge; the wall is whole however it is cut for it.
#[test]
fn walls_carry_what_their_ledges_shed() {
    let built = build(&house()).unwrap();
    let wall = &built.parts.iter().find(|(l, _)| l == "wall").unwrap().1;
    // How much runs at a point of a wall, by the triangle it lies in.
    let runs = |at: [f32; 3]| {
        let at = Vec3::from(at);
        let mut found = None;
        for t in wall.indices.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(wall.positions[t[k] as usize]));
            let n = (b - a).cross(c - a);
            let share = |p: Vec3, q: Vec3| (p - at).cross(q - at).dot(n) / n.length_squared();
            let w = [share(b, c), share(c, a), share(a, b)];
            if (at - a).dot(n.normalize()).abs() < 1e-3 && w.iter().all(|w| *w > -1e-4) {
                found = Some(
                    (0..3)
                        .map(|k| w[k] * (1.0 - wall.colors[t[k] as usize][3]))
                        .sum::<f32>(),
                );
            }
        }
        found.expect("a point on a wall")
    };
    // The sill reaches 0.1 m past a window from 5.5 to 6.5 m, its underside
    // 1.9 m up.
    let [end, middle, beside, low] =
        [[5.45, 1.85], [6.0, 1.85], [5.2, 1.85], [5.45, 0.3]].map(|[x, y]| runs([x, y, 0.0]));
    assert!(
        end > 0.45 && end > 1.5 * middle && middle > 0.1,
        "{end} {middle}"
    );
    assert!(beside == 0.0 && low < 0.2 * end, "{beside} {low}");
    assert!(runs([2.0, 4.7, 0.0]) > 0.2 && runs([2.0, 4.7, 6.0]) > 0.2);
    assert_eq!(runs([0.0, 4.7, 3.0]), 0.0);
    let area = |positions: &[[f32; 3]], indices: &[u32]| {
        (indices.as_chunks::<3>().0.iter())
            .map(|t| [0, 1, 2].map(|k| Vec3::from(positions[t[k] as usize])))
            .map(|[a, b, c]| (b - a).cross(c - a).length() / 2.0)
            .sum::<f32>()
    };
    assert!((area(&wall.positions, &wall.indices) - (36.0 * 5.0 - 1.0)).abs() < 1e-2);
}

/// Stacks stand on the ridges they are asked for, over the walls and through
/// the roof; silence means one on a house and two on a long one.
#[test]
fn chimneys_stand_through_the_ridge() {
    let own = Chimneys {
        count: None,
        width: 0.8,
        depth: 0.5,
        height: 1.0,
        inset: 0.3,
        cap: 0.0,
        projection: 0.0,
        pots: Some(1),
        pot_height: 0.4,
        pot_radius: 0.1,
        label: "stack".into(),
        pot_label: "pot".into(),
    };
    // Each stack's middle, and its lowest and highest point.
    let stacks = |length: f64, kind: RoofKind, count: Option<u32>| {
        let mut b = house();
        b.footprint[1].x = length;
        b.footprint[2].x = length;
        b.roof.kind = kind;
        b.roof.chimneys = Some(Chimneys {
            count,
            ..own.clone()
        });
        let built = build(&b).unwrap();
        let Some((_, m)) = built.parts.iter().find(|(l, _)| l == "stack") else {
            return Vec::new();
        };
        // A stack is a block: a top and four sides of four corners each.
        (m.positions.as_chunks::<20>().0.iter())
            .map(|p| {
                let (lo, hi) = p.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
                    (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p)))
                });
                ((lo + hi) / 2.0, lo.y, hi.y)
            })
            .collect::<Vec<_>>()
    };
    let slope = og_core::math::double::tan(40f64.to_radians()) as f32;
    let ridge = 5.0 + 3.0 * slope;

    let long = stacks(12.0, RoofKind::Gable, None);
    let mut at: Vec<f32> = long.iter().map(|s| s.0.x).collect();
    at.sort_by(f32::total_cmp);
    // Half a stack and the inset in from the end walls, to the search's step.
    assert_eq!(at.len(), 2);
    assert!(
        (at[0] - 0.7).abs() < 0.06 && (at[1] - 11.3).abs() < 0.06,
        "{at:?}"
    );
    for (mid, foot, head) in &long {
        assert!((mid.z - 3.0).abs() < 1e-3);
        assert!((head - ridge - 1.0).abs() < 1e-3);
        // Under the slope where it is lowest, over the walls.
        assert!(*foot < ridge - 0.25 * slope && *foot > 5.0);
    }
    assert_eq!(stacks(7.0, RoofKind::Gable, None).len(), 1);
    assert_eq!(stacks(12.0, RoofKind::Gable, Some(3)).len(), 3);
    assert_eq!(stacks(12.0, RoofKind::Gable, Some(0)).len(), 0);
    assert_eq!(stacks(12.0, RoofKind::Flat, None).len(), 0);
    // A pyramid's point; a shed's high wall, from within.
    let peak = stacks(6.0, RoofKind::Hip, None);
    assert!(peak.len() == 1 && (peak[0].0.x - 3.0).abs() < 1e-3);
    let shed = stacks(12.0, RoofKind::Shed, Some(1));
    assert!(shed.len() == 1 && shed[0].0.z > 5.0 && shed[0].0.z < 5.76);
}

/// The eave a wall tells of, which gutters hang from, is where the roof's is
/// drawn, in life and where a style sweeps it out; the walls stay.
#[test]
fn a_wall_tells_where_its_eave_is_drawn() {
    let styled = og_core::form::Form {
        roundness: 0.4,
        simplicity: 0.6,
        exaggeration: 0.5,
    };
    let [life, drawn] = [og_core::form::Form::LIFE, styled].map(|form| {
        let mut house = house();
        house.form = form;
        house.roof.overhang = 0.4;
        house.roof.thickness = 0.2;
        let built = build(&house).unwrap();
        // The front's, along z = 0, the house behind it.
        let eave = built.walls[0].eave.expect("a wall under an eave");
        let fascia = &(built.parts.iter().find(|(l, _)| l == "fascia"))
            .expect("fascia")
            .1;
        let least = |k: usize| {
            (fascia.positions.iter())
                .map(|p| f64::from(p[k]))
                .fold(f64::INFINITY, f64::min)
        };
        assert!((least(1) - eave.height).abs() < 1e-3, "{form:?} {eave:?}");
        assert!((least(2) + eave.out).abs() < 1e-3, "{form:?} {eave:?}");
        (eave, built.walls[0].top)
    });
    assert!(drawn.0.out > life.0.out + 0.3, "{life:?} {drawn:?}");
    assert_eq!(life.1, drawn.1);
}
