//! A corner chip must not cut through the body of the rock.

use glam::DVec3;
use og_core::form::Form;
use og_shape::generators::{Mesh, Rock, rock};

fn volume(mesh: &Mesh) -> f64 {
    let point = |i: u32| DVec3::from(mesh.positions[i as usize].map(f64::from));
    mesh.indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|&[a, b, c]| point(a).dot(point(b).cross(point(c))) / 6.0)
        .sum()
}

#[test]
fn corner_cuts_remove_at_most_their_own_bounding_boxes() {
    for seed in [1, 37, 83] {
        let mut recipe = Rock {
            seed,
            size: DVec3::ONE,
            facets: 18,
            anisotropy: 0.27,
            dip: 0.11,
            ledges: 3,
            chips: 0,
            chip_size: 0.08,
            relief: 0.0,
            detail: 0,
            ..Rock::default()
        };
        let blank = rock(&recipe).unwrap();
        recipe.chips = 19;
        let loss = volume(&blank) - volume(&rock(&recipe).unwrap());
        let side = recipe.chip_size;
        let bound = f64::from(recipe.chips) * side * side * side;
        assert!(loss > 0.0 && loss <= bound, "seed {seed}: lost {loss} m³");
        recipe.chip_size = 0.0;
        let untouched = rock(&recipe).unwrap();
        assert_eq!(untouched.positions, blank.positions);
        assert_eq!(untouched.indices, blank.indices);
    }
}

#[test]
fn chips_never_expose_the_clipping_box() {
    let mut recipe = Rock {
        seed: 37,
        dip: 0.31,
        strike: 0.0,
        ledges: 0,
        detail: 0,
        relief: 0.0,
        chip_size: 0.25,
        chips: 0,
        ..Rock::default()
    };
    let blank = rock(&recipe).unwrap();
    recipe.chips = 19;
    let chipped = rock(&recipe).unwrap();
    assert!(volume(&chipped) < volume(&blank));
    // Undo the final rotation onto the bed. An axis-aligned cut in the
    // blank's frame is no longer axis-aligned in the returned mesh.
    let (s, c) = og_core::math::double::sin_cos(recipe.dip);
    let unseat = glam::DQuat::from_rotation_arc(DVec3::Y, DVec3::new(s, c, 0.0));
    for mesh in [&blank, &chipped] {
        for tri in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|i| DVec3::from(mesh.positions[i as usize].map(f64::from)));
            let normal = unseat * (b - a).cross(c - a).normalize_or_zero();
            assert!(normal.abs().max_element() < 1.0 - 1e-9, "{normal}");
        }
    }
}

#[test]
fn a_jointed_rock_stands_on_square_sides() {
    // How much of its surface lies along its bedding or its two sets of joints, within 11°.
    let squareness = |jointed: f64, seed: u32| {
        let mesh = rock(&Rock {
            seed,
            size: DVec3::new(1.6, 0.6, 1.1),
            jointed,
            dip: 0.0,
            ledges: 0,
            relief: 0.0,
            detail: 0,
            ..Rock::default()
        })
        .unwrap();
        let (mut all, mut along) = (0.0, 0.0);
        for tri in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|i| DVec3::from(mesh.positions[i as usize].map(f64::from)));
            let area = (b - a).cross(c - a);
            all += area.length();
            if area.normalize_or_zero().abs().max_element() > 0.98 {
                along += area.length();
            }
        }
        along / all
    };
    for seed in [1, 37, 83, 749] {
        let [round, half, square] = [0.0, 0.5, 1.0].map(|j| squareness(j, seed));
        assert!(
            round < half && half < square,
            "seed {seed}: {round} {half} {square}"
        );
        assert!(square > 0.66, "seed {seed}: {square}");
    }
    let wrong = Rock {
        jointed: 1.1,
        ..Rock::default()
    };
    assert!(rock(&wrong).is_err());
}

#[test]
fn a_styled_rock_keeps_its_size_and_loses_its_edges() {
    let size = |m: &Mesh| {
        let at = || m.positions.iter().map(|p| DVec3::from(p.map(f64::from)));
        let (lo, hi) = (
            at().reduce(DVec3::min).unwrap(),
            at().reduce(DVec3::max).unwrap(),
        );
        assert!(lo.y.abs() < 1e-5, "stands at {}", lo.y);
        hi - lo
    };
    // An edge is a point lit two ways.
    let edges = |m: &Mesh| {
        let mut lit = std::collections::BTreeMap::new();
        let all = m.positions.iter().zip(&m.normals);
        all.filter(|(p, n)| *lit.entry(p.map(f32::to_bits)).or_insert(**n) != **n)
            .count()
    };
    for (seed, jointed) in [(4, 0.0), (9, 0.3), (21, 0.7)] {
        let life = Rock {
            seed,
            jointed,
            size: DVec3::new(2.4, 1.4, 1.9),
            ..Rock::default()
        };
        let styled = Rock {
            form: Form {
                roundness: 0.4,
                simplicity: 0.6,
                exaggeration: 0.2,
            },
            ..life.clone()
        };
        let (life, styled) = (rock(&life).unwrap(), rock(&styled).unwrap());
        let change = size(&styled) / size(&life);
        assert!(
            change.min_element() > 0.85 && change.max_element() < 1.2,
            "seed {seed}: {change}"
        );
        assert!(styled.indices.len() * 5 < life.indices.len());
        // Closed, each of its blocks: every side of a triangle is another's.
        let mut sides = std::collections::BTreeMap::new();
        for t in styled.indices.as_chunks::<3>().0 {
            let at = t.map(|i| styled.positions[i as usize].map(f32::to_bits));
            for (a, b) in [(at[0], at[1]), (at[1], at[2]), (at[2], at[0])] {
                *sides.entry((a, b)).or_insert(0) += 1;
                *sides.entry((b, a)).or_insert(0) -= 1;
            }
        }
        assert!(sides.values().all(|n| *n == 0), "seed {seed}: open");
        assert!(volume(&styled) > 0.0);
        assert!(edges(&life) > 0);
        assert_eq!(edges(&styled), 0, "seed {seed}");
    }
}
