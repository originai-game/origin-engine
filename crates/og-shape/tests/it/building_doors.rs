//! A building's front door leads in, whatever corner its lot is cut to.

use glam::DVec2;
use og_shape::generators::Mesh;
use og_shape::generators::building::{
    Building, Dressing, FacadePart, FacadeUse, Fill, Foundation, Ground, LeafMake, Level, OUTSIDE,
    Opening, Roof, RoofKind, Sides, Size, Steps, Storey, build,
};
use og_shape::generators::layout::{GridDesc, LayoutDesc, LotsDesc, Region, StreetDesc, layout};

const WALL: f64 = 0.35;
/// Half as wide as a body, and how far in from the door's face it goes.
const BODY: f64 = 0.3;
const IN: f64 = 1.3;

/// A house whose front is `parts` (a length, and whether it is the door's).
fn house(footprint: &[DVec2], parts: &[(Size, f64, bool)]) -> Building {
    Building {
        form: og_core::form::Form::LIFE,
        footprint: footprint.to_vec(),
        plot: Vec::new(),
        faces: Vec::new(),
        joined: Vec::new(),
        seed: 1,
        ground: Some(Ground {
            spacing: DVec2::splat(100.0),
            start: DVec2::splat(-2.0),
            columns: 5,
            rows: 5,
            heights: vec![0.0; 25],
        }),
        foundation: Foundation {
            level: Level::Highest,
            height: 0.0,
            plinth: 0.02,
            depth: 0.5,
        },
        storeys: vec![Storey {
            height: 3.0,
            inset: 0.0,
            slab: 0.0,
            rooms: Vec::new(),
        }],
        wall: WALL,
        stonework: None,
        openings: vec![Opening {
            width: 1.05,
            height: 2.2,
            sill: 0.0,
            rise: 0.0,
            kind: 0,
            depth: 0.1,
            dressing: None,
        }],
        facades: vec![
            (parts.iter())
                .map(|(size, length, door)| FacadePart {
                    size: *size,
                    length: *length,
                    opening: door.then_some(0),
                })
                .collect(),
        ],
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
            riser: 0.0,
            tread: 0.3,
            margin: 0.0,
        },
        corner: None,
        courses: Vec::new(),
        quoins: None,
    }
}

/// The front door's middle, and how near a body going straight in from it to
/// [`IN`] comes to the walls of the (convex) `footprint` it does not stand in;
/// none where its walls leave no floor.
fn way_in(footprint: &[DVec2], parts: &[(Size, f64, bool)]) -> Option<(DVec2, f64)> {
    let made = build(&house(footprint, parts)).ok()?;
    let door = (made.doors.iter())
        .find(|d| d.storey == 0 && d.rooms[1] == OUTSIDE)
        .expect("a front door");
    let at = DVec2::new(door.position.x, door.position.z);
    let n = footprint.len();
    let mid = footprint.iter().sum::<DVec2>() / n as f64;
    let inward = |i: usize| {
        let g = (footprint[(i + 1) % n] - footprint[i]).normalize().perp();
        g * (mid - footprint[i]).dot(g).signum()
    };
    let end = at + inward(0) * IN;
    let near = (1..n)
        .map(|i| (end - footprint[i]).dot(inward(i)) - WALL)
        .fold(f64::INFINITY, f64::min);
    Some((at, near))
}

#[test]
fn a_door_at_an_acute_corner_moves_no_further_along_than_one_can_walk_in() {
    // The side runs in at 45 degrees behind the front's first metres, which
    // seen from outside are at its far end in x.
    let acute = [[0.0, 0.0], [12.0, 0.0], [3.0, 9.0], [0.0, 9.0]].map(DVec2::from_array);
    let parts = [
        (Size::Abs, 3.0, true),
        (Size::Abs, 2.0, false),
        (Size::Repeat, 2.0, false),
    ];
    let (at, near) = way_in(&acute, &parts).unwrap();
    assert!(near >= BODY, "{near} m to the wall beside it");
    // Past the first part, not to the far end.
    assert!((at.x - 8.5).abs() < 1e-9, "{at}");

    // Where one walks straight in, it is where the facade has it.
    let square = [[0.0, 0.0], [12.0, 0.0], [12.0, 9.0], [0.0, 9.0]].map(DVec2::from_array);
    assert!((way_in(&square, &parts).unwrap().0.x - 10.5).abs() < 1e-9);
}

/// A sliver of a lot between two streets has no floor to walk in on.
#[test]
fn a_house_no_door_of_which_leads_in_is_an_error() {
    let sliver = [[0.0, 0.0], [3.1, 0.0], [0.0, 3.1]].map(DVec2::from_array);
    let parts = [(Size::Fill, 1.0, true)];
    let Err(why) = build(&house(&sliver, &parts)) else {
        panic!("it stands");
    };
    assert!(why.contains("a door"), "{why}");
}

/// Every lot of a town that is wide and deep enough for a house has one whose
/// door leads in, at every corner its blocks have.
#[test]
fn every_front_door_of_a_town_leads_in_whatever_its_seed() {
    let (mut houses, mut corners) = (0, 0);
    for seed in 0..24 {
        let town = layout(&LayoutDesc {
            seed,
            region: Region::Area(
                [[-90.0, -70.0], [80.0, -80.0], [95.0, 60.0], [-70.0, 85.0]]
                    .map(DVec2::from_array)
                    .to_vec(),
            ),
            grid: Some(GridDesc {
                size: DVec2::new(62.0, 48.0),
                turn: seed as f64 * 7.0,
                jitter: 0.2,
                width: 6.0,
                sidewalk: 2.0,
            }),
            streets: vec![StreetDesc {
                name: "across".into(),
                points: vec![DVec2::new(-120.0, -40.0), DVec2::new(130.0, 35.0)],
                width: 7.0,
                sidewalk: 2.5,
            }],
            lots: LotsDesc {
                width: [7.0, 11.0],
                depth: [11.0, 14.0],
            },
            props: Vec::new(),
        })
        .unwrap();
        for lot in &town.lots {
            let q = &lot.footprint;
            let deep = (q.iter().map(|p| (*p - q[0]).perp_dot(q[1] - q[0]).abs()))
                .fold(0.0, f64::max)
                / lot.frontage;
            if q.len() < 4 || lot.frontage < 7.0 || deep < 8.0 {
                continue;
            }
            let last = q[q.len() - 1];
            let ends = [(q[1] - q[0], last - q[0]), (q[0] - q[1], q[2] - q[1])];
            let acute = ends.map(|(a, b)| a.normalize().dot(b.normalize()) > 0.5);
            if acute == [true, true] && lot.frontage < 10.0 {
                continue;
            }
            for parts in [
                [(Size::Abs, 3.0, true), (Size::Repeat, 2.0, false)],
                [(Size::Repeat, 2.3, false), (Size::Abs, 2.0, true)],
            ] {
                let Some((at, near)) = way_in(q, &parts) else {
                    continue;
                };
                assert!(near >= BODY, "seed {seed}: door {at}, {near} m: {q:?}");
            }
            houses += 1;
            let fronts = lot.sides.iter().filter(|s| **s == Sides::Front).count();
            corners += u32::from(fronts > 1);
        }
    }
    assert!(houses > 1000 && corners > 100, "{houses} {corners}");
}

/// The leaf of a front door made as `make` says.
fn leaf(make: LeafMake) -> og_shape::generators::building::Leaf {
    let square = [[0.0, 0.0], [12.0, 0.0], [12.0, 9.0], [0.0, 9.0]].map(DVec2::from_array);
    let mut house = house(&square, &[(Size::Fill, 1.0, true)]);
    house.openings[0].dressing = Some(Dressing {
        frame: 0.08,
        frame_depth: 0.12,
        inset: 0.05,
        fill: Fill::Leaf,
        leaf: make,
        bars: [0, 0],
        bar: 0.0,
        sill: None,
        lintel: None,
        canopy: None,
    });
    let made = build(&house).unwrap();
    made.doors.into_iter().find_map(|d| d.leaf).expect("a leaf")
}

/// What `m`'s triangles cover seen along z, those facing +z and those facing
/// -z, and its bounds.
fn seen(m: &Mesh) -> ([f64; 2], [[f64; 2]; 3]) {
    let p = |i: u32| m.positions[i as usize].map(f64::from);
    let mut faces = [0.0; 2];
    for t in m.indices.chunks(3) {
        let [a, b, c] = [p(t[0]), p(t[1]), p(t[2])];
        let area = ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2.0;
        faces[usize::from(area < 0.0)] += area.abs();
        // Its normals are its winding's.
        let n = f64::from(m.normals[t[0] as usize][2]);
        assert!(area.abs() < 1e-7 || n * area > 0.0, "{area} {n}");
    }
    let across = |k: usize| {
        (m.positions.iter().map(|p| f64::from(p[k])))
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], v| {
                [lo.min(v), hi.max(v)]
            })
    };
    (faces, [across(0), across(1), across(2)])
}

/// What turns, collides and is walked past is the leaf's own box, so its
/// boards fill it and nothing but ironwork stands out.
#[test]
fn a_leaf_of_boards_shuts_its_doorway_and_only_its_ironwork_stands_out() {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-5;
    for make in [
        LeafMake::default(),
        LeafMake {
            board: 0.0,
            ledges: 0,
            iron: false,
        },
        LeafMake {
            board: 0.3,
            ledges: 2,
            iron: true,
        },
    ] {
        let l = leaf(make);
        let ([out, _], bounds) = seen(&l.mesh);
        assert!(near(out, l.width * l.height), "{make:?}: a gap, {out}");
        let half = l.thickness / 2.0;
        for (got, want) in bounds
            .iter()
            .zip([[0.0, l.width], [0.0, l.height], [-half, half]])
        {
            assert!(
                near(got[0], want[0]) && near(got[1], want[1]),
                "{make:?}: {got:?}"
            );
        }
        assert_eq!(make.iron, !l.iron.indices.is_empty());
        if make.iron {
            let (_, [x, y, z]) = seen(&l.iron);
            assert!(x[0] >= -0.0121 && x[1] <= l.width, "{x:?}");
            assert!(y[0] >= 0.0 && y[1] <= l.height, "{y:?}");
            assert!(z[0] >= -half - 0.05 && z[1] <= half + 0.05, "{z:?}");
        }
    }
}
