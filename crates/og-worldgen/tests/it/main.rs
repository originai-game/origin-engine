//! og-worldgen's contract: a sample's value depends on its lattice index
//! alone, so adjacent tiles share their edge exactly and a halo computes
//! the neighbour's samples (the review's reproduction 1, raw noise in the
//! world frame and after erosion), and erosion keeps its books
//! (reproduction 8).

mod falls;
mod grid;

mod place;
mod settle;
mod spline;

use og_core::noise::{Fbm, NoiseKind};
use og_worldgen::sample::{self, Noise};
use og_worldgen::{Lattice, Region};

/// Triangles missing from a surface: three places joined by edges that each
/// have a face on one side only.
fn pinholes(m: &og_worldgen::cliffs::CliffMesh) -> usize {
    use std::collections::{BTreeMap, BTreeSet};
    let place = |i: u32| m.positions[i as usize].map(f32::to_bits);
    let mut sides = BTreeMap::new();
    for t in m.indices.as_chunks::<3>().0 {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *sides.entry((place(a), place(b))).or_insert(0) += 1;
            *sides.entry((place(b), place(a))).or_insert(0) -= 1;
        }
    }
    let open: BTreeSet<_> = sides.iter().filter(|e| *e.1 > 0).map(|e| *e.0).collect();
    let on = |a| open.range((a, [0; 3])..=(a, [u32::MAX; 3])).map(|e| e.1);
    let round = |&(a, b): &([u32; 3], [u32; 3])| on(b).any(|c| open.contains(&(c, a)));
    open.iter().filter(|e| round(e)).count() / 3
}

/// The rock of the walls beside the falls here.
fn fall_rock(seed: u32) -> og_worldgen::cliffs::Cliffs {
    og_worldgen::cliffs::Cliffs {
        slope: 0.,
        height: 0.,
        step: 0.07,
        relief: 0.52,
        bed: 0.58,
        hard: 0.72,
        joint: 1.15,
        batter: 0.,
        ledges: None,
        talus: 0.,
        layer: None,
        apron: None,
        rock: Default::default(),
        strata: Default::default(),
        seed,
    }
}

#[test]
fn headwall_tracks_each_bank_without_moving_the_channel() {
    use og_worldgen::{
        cliffs::headwall,
        terrain::{Bank, RiverPoint},
    };
    let a = RiverPoint {
        width: 2.,
        banks: [Bank { run: 3., rise: 1. }; 2],
        depth: 0.5,
        level: 5.,
        ..Default::default()
    };
    let b = RiverPoint {
        z: 2.,
        level: 0.,
        ..a
    };
    let build = |seed: u32, offset: f32| {
        headwall(&a, &b, 0, &fall_rock(seed), false, seed, 0.25, |q| {
            let edge = if q.x > 0. { offset } else { 0. };
            if q.y < edge { 6. } else { 0. }
        })
        .0
    };
    let original = build(17, 0.);
    let shifted = build(17, 1.);
    // A small step in the same channel leaves the ground beyond the cut
    // banks intact, even with a scarp running on across the valley.
    let step = RiverPoint {
        z: 0.5,
        level: 4.4,
        ..a
    };
    let (rib, cut) = headwall(&a, &step, 0, &fall_rock(17), false, 17, 0.25, |q| {
        if q.y < 0. { 5.5 } else { 4. }
    });
    let bank = a.width * 0.5 + a.bank();
    assert!(!rib.indices.is_empty());
    assert!(cut.iter().all(|q| q.x.abs() < bank));
    // A fracture may split the shading, never the physical surface.
    let mut vertices = std::collections::BTreeMap::new();
    let mut sharp = false;
    for (p, n) in original.positions.iter().zip(&original.normals) {
        if let Some(normal) = vertices.insert(p.map(f32::to_bits), *n) {
            sharp |= og_core::glam::Vec3::from(*n).dot(normal.into()) < 0.8;
        }
        assert!((og_core::glam::Vec3::from(*n).length() - 1.).abs() < 1e-5);
    }
    assert!(sharp);
    let walls: Vec<_> = (0..24).map(|seed| build(seed, 0.)).collect();
    // Of thin beds as well, whose blocks are longer than the channel is wide.
    let slabs = (0..24).map(|seed| {
        let slabs = og_worldgen::cliffs::Cliffs {
            bed: 0.35,
            joint: 5.,
            ..fall_rock(seed)
        };
        headwall(&a, &b, 0, &slabs, false, seed, 0.25, |q| {
            if q.y < 0. { 6. } else { 0. }
        })
        .0
    });
    let every: Vec<_> = walls.iter().cloned().chain(slabs).collect();
    for (seed, wall) in every.iter().enumerate() {
        assert_eq!(pinholes(wall), 0, "holes in wall {seed}");
    }
    // How far the rock reaches downstream where the plane at `x` cuts it.
    let profile = |mesh: &og_worldgen::cliffs::CliffMesh, x: f32| {
        let tris = mesh.indices.as_chunks::<3>().0.iter();
        tris.flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
            .map(|(i, j)| (mesh.positions[i as usize], mesh.positions[j as usize]))
            .filter(|(p, q)| (p[0] < x) != (q[0] < x))
            .map(|(p, q)| p[2] + (q[2] - p[2]) * (x - p[0]) / (q[0] - p[0]))
            .reduce(f32::max)
            .unwrap()
    };
    let shift = |x: f32| profile(&shifted, x) - profile(&original, x);
    for x in [-4., 0.] {
        assert!(shift(x).abs() < 0.05, "at {x}: {}", shift(x));
    }
    // The moved bank's wing goes with it. Its rock breaks where it now
    // stands, so a place on any one wall may differ by half a metre, but on
    // the mean of them all by centimetres.
    let places: Vec<f32> = (0..30).map(|k| 2.2 + 0.1 * k as f32).collect();
    let mut wing = vec![0.; places.len()];
    for (seed, from) in (0..).zip(&walls) {
        let to = build(seed, 1.);
        for (sum, &x) in wing.iter_mut().zip(&places) {
            *sum += (profile(&to, x) - profile(from, x)) / walls.len() as f32;
        }
    }
    let mean = wing.iter().sum::<f32>() / wing.len() as f32;
    assert!((mean - 1.).abs() < 0.03, "the wing moved {mean}");
    let worst = wing.iter().map(|s| (s - 1.).abs()).fold(0., f32::max);
    assert!(
        worst < 0.15,
        "a place on the wing moved {worst} out of step"
    );
    // The entire outer bank can be higher than the upstream water.
    // A contour fixed to the pool then misses the bank altogether.
    let (raised, _) = headwall(&a, &b, 0, &fall_rock(17), false, 17, 0.25, |q| {
        let rise = if q.x > 1.5 { 7. } else { 0. };
        let edge = if q.x > 0. { 1. } else { 0. };
        rise + if q.y < edge { 6. } else { 0. }
    });
    assert!(
        raised
            .positions
            .iter()
            .any(|&[x, y, z]| { (x - 5.).abs() < 0.1 && y > 11. && z > 1. })
    );
    assert_eq!(profile(&raised, -4.), profile(&original, -4.));

    // Moving either shoulder cannot change the spillway, including the
    // submerged return. The jet needs room below the lip as well as at it.
    // Only what runs back from the rock's lowest edge, under the pool's bed,
    // ends where the rock beside it does.
    let bed = b.level - b.depth;
    // An arris rounds by what lies near it, so the rock at the very edge of
    // the channel may give by less than can be seen. A bank's own rock may
    // lie over the edge, far back from the lip.
    let channel = |m: &og_worldgen::cliffs::CliffMesh| -> Vec<og_core::glam::Vec3> {
        use og_core::glam::Vec3;
        (m.positions.iter().zip(&m.uvs))
            .filter(|(p, uv)| uv[0].abs() < a.width * 0.45 && p[1] > bed + 0.3)
            .map(|(&p, _)| Vec3::from(p))
            .collect()
    };
    let (still, moved) = (channel(&original), channel(&raised));
    assert!(
        still.len() > 500,
        "too little of the channel: {}",
        still.len()
    );
    for (from, to) in [(&still, &moved), (&moved, &still)] {
        for p in from {
            let off = to.iter().map(|q| q.distance(*p)).fold(f32::MAX, f32::min);
            assert!(off < 0.02, "the channel moved {off} at {p}");
        }
    }
    // Two metres under the pool's level no rock of any wall reaches the jet's
    // underside, which leaves the bed at the speed of a wave on its depth.
    let reach = (2. * a.depth * (2. - a.depth)).sqrt();
    for (seed, wall) in every.iter().enumerate() {
        let level = a.level - 2.;
        let tris = wall.indices.as_chunks::<3>().0.iter();
        let throat = tris
            .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
            .map(|(i, j)| (wall.positions[i as usize], wall.positions[j as usize]))
            .filter(|(p, q)| (p[1] < level) != (q[1] < level))
            .map(|(p, q)| {
                let t = (level - p[1]) / (q[1] - p[1]);
                [0, 2].map(|k| p[k] + (q[k] - p[k]) * t)
            })
            .filter(|[x, _]| x.abs() < a.width * 0.32)
            .map(|[_, z]| z)
            .reduce(f32::max);
        assert!(
            throat.is_some_and(|z| z < reach),
            "{throat:?} in wall {seed}"
        );
    }
}

/// Behind a high fall stands rock, block out before block as in a cliff, from
/// under the lip to the pool: the ground is nowhere before it, nor it before
/// the jet.
#[test]
fn a_high_falls_wall_is_rock_between_the_ground_and_the_jet() {
    use og_core::glam::Vec2;
    use og_worldgen::cliffs::{Cliffs, headwall};
    use og_worldgen::graph::NoStore;
    use og_worldgen::terrain::{Fall, Recipe, Source, Step, Water, is_fall};
    let (columns, rows) = (121u32, 241u32);
    let heights: Vec<f32> = (0..columns * rows)
        .map(|i| {
            let (x, z) = ((i % columns) as f32 - 60.0, (i / columns) as f32 - 120.0);
            (if z < 0.0 { 40.0 } else { 20.0 }) - 0.04 * z + 0.08 * x.abs()
        })
        .collect();
    let made = Recipe {
        columns,
        rows,
        size: [120.0, 240.0],
        seed: 1,
        sea: None,
        control: None,
        holes: None,
        source: Source::Heights(heights.into()),
        steps: vec![Step::Water(Water {
            source: 20_000.0,
            width: 4.0,
            falls: vec![Fall {
                at: [0.0, 0.0],
                width: 8.0,
            }],
            ..Water::default()
        })],
    }
    .run(&mut NoStore, &mut |_, _| {})
    .unwrap();
    let (heights, waters) = (made.heights, made.water.unwrap());
    let ground = |q: Vec2| {
        let q = q.clamp(Vec2::ZERO, Vec2::new(119.9, 239.9));
        let (i, j) = (q.x as usize, q.y as usize);
        let at = |i: usize, j: usize| heights[j * columns as usize + i];
        let across = |j: usize| at(i, j) + (at(i + 1, j) - at(i, j)) * q.x.fract();
        across(j) + (across(j + 1) - across(j)) * q.y.fract()
    };
    let run = |p: &[og_worldgen::terrain::RiverPoint]| {
        Vec2::new(p[1].x - p[0].x, p[1].z - p[0].z).length()
    };
    let fall = (waters.rivers.iter())
        .flat_map(|r| r.stations.windows(2))
        .find(|p| p[0].level - p[1].level > 10.0 && is_fall(p[0].level - p[1].level, run(p)))
        .unwrap();
    let (a, b) = (&fall[0], &fall[1]);
    let (drop, long) = (a.level - b.level, run(fall));
    let flow = Vec2::new(b.x - a.x, b.z - a.z) / long;
    let across = Vec2::new(flow.y, -flow.x);
    let of = Cliffs {
        relief: 1.0,
        ..fall_rock(17)
    };
    let (wall, _) = headwall(a, b, 0, &of, false, 17, 1.0, ground);
    assert_eq!(pinholes(&wall), 0);
    let mut relief = 0.0f32;
    for x in [-3.0, -1.5, 0.0, 1.5, 3.0f32] {
        for under in 2..(drop as i32 - 1) {
            let y = a.level - under as f32;
            let on = |q: &&[f32; 3]| {
                let d = Vec2::new(q[0] - a.x, q[2] - a.z);
                (d.dot(across) - x).abs() < 0.5 && (q[1] - y).abs() < 0.5
            };
            let out = (wall.positions.iter().filter(on))
                .map(|q| Vec2::new(q[0] - a.x, q[2] - a.z).dot(flow));
            let [near, far] = out.fold([f32::MAX, f32::MIN], |[n, f], d| [n.min(d), f.max(d)]);
            assert!(far > f32::MIN, "no rock {under} m under the lip at {x}");
            relief = relief.max(far - near);
            let step = (0..60)
                .map(|k| 0.1 * k as f32)
                .take_while(|&d| ground(Vec2::new(a.x, a.z) + across * x + flow * d) > y)
                .last();
            let step = step.unwrap_or(0.0);
            assert!(
                far > step - 0.1,
                "ground {step} m out, rock {far}, {under} m under"
            );
            let jet = long * ((under as f32 + 0.5) / drop).sqrt();
            assert!(
                far < jet,
                "rock {far} m out, the jet {jet}, {under} m under"
            );
        }
    }
    assert!(relief > 0.6, "{relief}");
}

/// The rock at a fall's lip parts a wide, shallow stream in two, lets a deep
/// one over in one sheet, and dams neither half.
#[test]
fn a_headwalls_sill_leaves_the_river_its_depth() {
    use og_core::glam::{Vec2, Vec3, Vec3Swizzles};
    use og_worldgen::{
        cliffs::headwall,
        terrain::{Bank, RiverPoint},
    };
    let deep = RiverPoint {
        width: 2.2,
        banks: [Bank { run: 3., rise: 1. }; 2],
        depth: 0.7,
        level: 5.,
        ..Default::default()
    };
    let shallow = RiverPoint {
        width: 6.,
        depth: 0.5,
        ..deep
    };
    for (a, seed) in (0..48).map(|k| ([deep, shallow][k % 2], k as u32 / 2)) {
        let b = RiverPoint {
            z: 2.,
            level: 0.,
            ..a
        };
        let half = 0.5 * a.width;
        let (wall, _) = headwall(&a, &b, 0, &fall_rock(seed), false, seed, 0.25, |q| {
            if q.y < 0. { 6. } else { 0. }
        });
        let faces: Vec<_> = (wall.indices.as_chunks::<3>().0.iter())
            .map(|t| t.map(|i| Vec3::from(wall.positions[i as usize])))
            .collect();
        // The highest rock at each place across, wherever along the flow.
        let sill = |x: f32| {
            let across = |t: &&[Vec3; 3]| t.iter().any(|q| q.x < x) != t.iter().all(|q| q.x < x);
            let here: Vec<_> = faces.iter().filter(across).collect();
            (0..24)
                .flat_map(|k| {
                    let q = Vec2::new(x, 0.05 * k as f32 - 0.2);
                    here.iter().filter_map(move |&&[a, b, c]| {
                        let area = (b - a).xz().perp_dot((c - a).xz());
                        let u = (q - a.xz()).perp_dot((c - a).xz()) / area;
                        let v = (b - a).xz().perp_dot(q - a.xz()) / area;
                        (u >= 0. && v >= 0. && u + v <= 1.)
                            .then_some(a.y + (b.y - a.y) * u + (c.y - a.y) * v)
                    })
                })
                .fold(f32::MIN, f32::max)
        };
        for side in [-1., 1.] {
            // Half the river's depth at least, over a fifth of its half.
            let open = (0..22)
                .filter(|k| sill(side * half / 22. * *k as f32) < a.level - 0.5 * a.depth)
                .count();
            assert!(open >= 5, "seed {seed}, side {side}: {open} of 22 open");
        }
        let middle = (-10..=10)
            .map(|k| sill(0.05 * half * k as f32))
            .fold(f32::MIN, f32::max);
        if a.width > 4. {
            assert!(middle > a.level, "seed {seed}: the spur lies under water");
        } else {
            let over = (a.level - middle) / a.depth;
            assert!(over > 0.3, "seed {seed}: {over} of the depth runs over");
        }
    }
}

#[test]
fn a_headwall_is_bedded_to_the_top_of_a_high_bank() {
    use og_worldgen::{
        cliffs::headwall,
        terrain::{Bank, RiverPoint},
    };
    let a = RiverPoint {
        width: 2.,
        banks: [Bank { run: 3., rise: 1. }; 2],
        depth: 0.5,
        level: 5.,
        ..Default::default()
    };
    let b = RiverPoint {
        z: 2.,
        level: 0.,
        ..a
    };
    let (wall, _) = headwall(&a, &b, 0, &fall_rock(17), false, 17, 0.25, |q| {
        if q.y < 0. { 15. } else { 0. }
    });
    // The area of the wings' level rock: the tops and undersides of beds.
    let ledges = |low: f32, high: f32| {
        let tris = wall.indices.as_chunks::<3>().0.iter();
        tris.map(|t| t.map(|i| og_core::glam::Vec3::from(wall.positions[i as usize])))
            .filter(|t| {
                let at = (t[0] + t[1] + t[2]) / 3.;
                (3.5..6.).contains(&at.x.abs()) && (low..high).contains(&at.y)
            })
            .map(|[a, b, c]| (b - a).cross(c - a))
            .filter(|n| n.y.abs() > 0.7 * n.length())
            .map(|n| 0.5 * n.length())
            .sum::<f32>()
    };
    assert!(ledges(6., 9.) > 1.);
    assert!(ledges(11., 14.) > 0.5 * ledges(6., 9.));
}

#[test]
fn a_headwalls_crest_hangs_no_curtain_where_the_hill_falls_away() {
    use og_core::glam::Vec3;
    use og_worldgen::{
        cliffs::headwall,
        terrain::{Bank, RiverPoint},
    };
    let a = RiverPoint {
        width: 2.,
        banks: [Bank { run: 3., rise: 1. }; 2],
        depth: 0.5,
        level: 5.,
        ..Default::default()
    };
    let b = RiverPoint {
        z: 2.,
        level: 0.,
        ..a
    };
    // A rib of a hill, whose far side is as low as the pool.
    for seed in 0..8 {
        let (wall, _) = headwall(&a, &b, 0, &fall_rock(seed), false, seed, 0.25, |q| {
            if (-3.2..0.).contains(&q.y) { 8. } else { 0. }
        });
        for t in wall.indices.as_chunks::<3>().0 {
            let y = t.map(|i| Vec3::from(wall.positions[i as usize]).y);
            let falls = y.iter().fold(f32::MIN, |a, &b| a.max(b))
                - y.iter().fold(f32::MAX, |a, &b| a.min(b));
            assert!(falls < 2.5, "a triangle falls {falls} m, seed {seed}");
        }
    }
}

#[test]
fn a_bent_wall_reads_steep_ground_and_leaves_its_top_level() {
    use og_core::glam::Vec3;
    use og_worldgen::cliffs::{Cliffs, cliffs};
    let region = Region {
        start: [0, 0],
        size: [161, 161],
        halo: 0,
    };
    for (seed, amplitude, frequency) in [(51, 3.5, 0.1), (5, 2., 0.1)] {
        let mut field = og_worldgen::Field::from_fn(region, |c, r| {
            let bend = 20. + amplitude * og_core::math::sin_cos(r as f32 * frequency).0;
            10. * (1. - ((c as f32 * 0.25 - bend) / 3.).clamp(0., 1.))
        });
        let built = cliffs(
            &Lattice { spacing: [0.25; 2] },
            &mut field,
            &vec![false; region.len()],
            Default::default(),
            &Cliffs {
                strata: Default::default(),
                slope: 50.,
                height: 3.,
                step: 0.5,
                relief: 0.6,
                bed: 0.9,
                hard: 0.5,
                joint: 1.5,
                batter: 6.,
                ledges: None,
                talus: 0.,
                layer: None,
                apron: None,
                rock: Default::default(),
                seed,
            },
        )
        .unwrap();
        // The renderer takes a face's material from the ground a cell and a
        // half out along its normal. Down to a thick bed (2 m) under the crest
        // blocks have fallen, and the sides of the gaps stand among level tops.
        let (mut level, mut all) = (0, 0);
        for face in &built.faces {
            // The crest by each half metre of the strike, and the lowest near.
            let mut crest = [f32::MIN; 81];
            for q in &face.positions {
                let top = &mut crest[(q[2] * 2.).clamp(0., 80.) as usize];
                *top = top.max(q[1]);
            }
            let under = |z: f32| {
                let k = (z * 2.) as usize;
                crest[k - 5..=k + 5]
                    .iter()
                    .copied()
                    .fold(f32::MAX, f32::min)
                    - 2.
            };
            for t in face.indices.as_chunks::<3>().0 {
                let mean = |of: &[[f32; 3]]| {
                    t.iter().map(|&k| Vec3::from(of[k as usize])).sum::<Vec3>() / 3.
                };
                let (at, n) = (
                    mean(&face.positions),
                    mean(&face.normals).normalize_or_zero(),
                );
                if n.y.abs() > 0.45
                    || !(6. ..34.).contains(&at.z)
                    || !(1. ..under(at.z)).contains(&at.y)
                {
                    continue;
                }
                // Where a face's edge runs back into the hill nothing shows.
                let i = (at.z * 4.) as usize * 161 + (at.x * 4.) as usize;
                if [i, i + 1, i + 161, i + 162]
                    .iter()
                    .all(|&i| field.data[i] > at.y)
                {
                    continue;
                }
                let i = (at.z * 4. + 1.5 * n.z) as usize * 161 + (at.x * 4. + 1.5 * n.x) as usize;
                all += 4;
                level += [i, i + 1, i + 161, i + 162]
                    .iter()
                    .filter(|&&i| built.walls[i] < 60.)
                    .count();
            }
        }
        assert!(all > 1000);
        assert_eq!(level, 0, "of {all} samples read, seed {seed}");
        // Half a metre back from the edge the top is no rock face.
        for i in 24 * 161..136 * 161 {
            if field.data[i..i + 3].iter().all(|&h| h > 9.99) {
                assert!(built.walls[i] < 60., "bare top at {i}, seed {seed}");
            }
        }
    }
}

#[test]
fn cliff_lips_stop_at_the_local_crest() {
    use og_worldgen::cliffs::{Cliffs, cliffs};
    let region = Region {
        start: [0, 0],
        size: [161, 33],
        halo: 0,
    };
    // The smoothed top of the wall stands above the saddle. Following
    // that elevation across the ridge would stretch the lip into space.
    let mut field = og_worldgen::Field::from_fn(region, |c, r| {
        let crest = if r < 3 { 14.0 } else { 16.0 + r as f32 / 16. };
        (20.0 - (c as f32 - 80.0).abs() * 2.0).clamp(0.0, crest)
    });
    let built = cliffs(
        &Lattice { spacing: [1.0; 2] },
        &mut field,
        &vec![false; region.len()],
        Default::default(),
        &Cliffs {
            strata: Default::default(),
            slope: 54.0,
            height: 6.0,
            step: 1.0,
            relief: 0.5,
            bed: 2.0,
            hard: 0.5,
            joint: 3.0,
            batter: 8.0,
            ledges: None,
            talus: 0.2,
            layer: None,
            apron: None,
            rock: Default::default(),
            seed: 7,
        },
    )
    .unwrap();
    assert!(!built.faces.is_empty());
    for face in built.faces {
        for [x, _, _] in face.positions {
            assert!((x - 80.0).abs() < 16.0, "lip at {x}");
        }
    }
}

/// A hillside is stepped by beds that run on along all of it, dipping as the
/// pile does, its ground under the rock; gentler ground keeps its soil.
#[test]
fn ledges_follow_their_beds_along_the_hill() {
    use og_core::glam::Vec3;
    use og_worldgen::cliffs::{Cliffs, Ledges, cliffs};
    let region = Region {
        start: [0, 0],
        size: [129, 97],
        halo: 0,
    };
    let lattice = Lattice {
        spacing: [0.5, 0.5],
    };
    let strata = og_worldgen::strata::Strata {
        dip: 8.0,
        azimuth: 0.0,
        ..Default::default()
    };
    let bed = 0.5;
    // It climbs along z, flat at its foot, and bends in and out along x.
    let hill = |rise: f32| {
        og_worldgen::Field::from_fn(region, |c, r| {
            let bend = 2.0 * og_core::math::sin_cos(c as f32 * 0.08).0;
            ((r as f32 * 0.5 - 8.0 + bend) * rise).max(0.0)
        })
    };
    let rocky = |field: &mut og_worldgen::Field<f32>, fallen: f32, contrast: f32| {
        let p = Cliffs {
            strata,
            slope: 80.0,
            height: 100.0,
            step: 1.0,
            relief: 0.4,
            bed,
            hard: 0.5,
            joint: 2.0,
            batter: 5.0,
            ledges: Some(Ledges {
                slope: 38.0,
                rise: 1.0,
                fallen,
                reach: 3.0,
                fill: 1.0,
            }),
            talus: 0.2,
            layer: None,
            apron: None,
            rock: og_worldgen::cliffs::Rock {
                contrast,
                ..Default::default()
            },
            seed: 7,
        };
        cliffs(
            &lattice,
            field,
            &vec![false; region.len()],
            Default::default(),
            &p,
        )
        .unwrap()
    };
    let step = |field: &mut og_worldgen::Field<f32>, fallen: f32| rocky(field, fallen, 0.0);
    let mut gentle = hill(0.4);
    assert!(step(&mut gentle, 0.3).faces.is_empty());
    assert_eq!(gentle, hill(0.4));

    let mut field = hill(1.1);
    let built = step(&mut field, 0.3);
    // The renderer blends a face's foot into the ground by how high it stands.
    assert!(built.faces.iter().all(|m| m.rise == 1.0));
    // Of each bed: the least and most height in the pile, and place along x.
    let mut beds = std::collections::BTreeMap::new();
    for m in &built.faces {
        for (&[x, y, z], &bed) in m.positions.iter().zip(&m.beds) {
            let level = strata.level(f64::from(x), f64::from(z), y) as f32;
            let on = beds.entry(bed).or_insert([level, level, x, x]);
            *on = [
                on[0].min(level),
                on[1].max(level),
                on[2].min(x),
                on[3].max(x),
            ];
        }
    }
    assert!(beds.len() > 20, "{} beds", beds.len());
    // Its thickest is 2.2 of the mean, and a riser's foot reaches 0.35 m down.
    assert!(beds.values().all(|b| b[1] - b[0] < 2.2 * bed + 0.4));
    // They leave the hill only where it ends: at its foot, its top and, as
    // they dip, at its sides.
    let long = beds.values().filter(|b| b[3] - b[2] > 50.0).count();
    assert!(
        2 * long > beds.len(),
        "{long} of {} beds run on",
        beds.len()
    );
    // Rock over every sample of the slope, and none of the ground through it.
    let over = |built: &og_worldgen::cliffs::Built, c: usize, r: usize| {
        let at = [c as f32 * 0.5, r as f32 * 0.5];
        let mut top = f32::MIN;
        for m in &built.faces {
            for t in m.indices.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|v| m.positions[v as usize]);
                let cross = |a: [f32; 3], b: [f32; 3], p: [f32; 2]| {
                    (b[0] - a[0]) * (p[1] - a[2]) - (b[2] - a[2]) * (p[0] - a[0])
                };
                let area = cross(a, b, [c[0], c[2]]);
                let (u, v) = (cross(b, c, at) / area, cross(c, a, at) / area);
                if area.abs() > 1e-6 && u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                    top = top.max(u * a[1] + v * b[1] + (1.0 - u - v) * c[1]);
                }
            }
        }
        top
    };
    let (mut on, mut all) = (0, 0);
    for r in (32..84).step_by(3) {
        for c in (8..120).step_by(5) {
            let top = over(&built, c, r);
            all += 1;
            on += usize::from(top > f32::MIN);
            assert!(
                top == f32::MIN || field.at(c, r) < top,
                "ground over rock at {c}, {r}"
            );
        }
    }
    assert!(10 * on > 9 * all, "rock over {on} of {all}");
    // What has fallen lies at the foot, below the rock.
    let loose: Vec<usize> = (0..region.len())
        .filter(|&i| built.aprons[i] > 0.5)
        .collect();
    assert!(loose.len() > 60);
    let under = (loose.iter()).filter(|&&i| over(&built, i % 129, i / 129) > field.data[i]);
    assert!(20 * under.count() < loose.len());

    // Where soil holds, the more has fallen the more of the rock it hides.
    let [whole, broken] = [0.0, 0.6].map(|fallen| {
        let built = step(&mut hill(0.85), fallen);
        let places = (32..84)
            .step_by(3)
            .flat_map(|r| (8..120).step_by(5).map(move |c| (c, r)));
        places
            .filter(|&(c, r)| over(&built, c, r) > f32::MIN)
            .count()
    });
    assert!(4 * broken < 3 * whole, "{broken} of {whole} left");
    assert!(broken > 0);

    // Nor does soil hold on a bank a few metres high because the ground eases
    // over it: three of them, 2.5 m of 1.5 up and 3 m of 0.3.
    let mut banks = og_worldgen::Field::from_fn(region, |_, r| {
        let on = (r as f32 * 0.5 - 8.0).clamp(0.0, 16.5);
        let under = (on / 5.5).floor();
        let on = on - 5.5 * under;
        4.65 * under + 1.5 * on.min(2.5) + 0.3 * (on - 2.5).max(0.0)
    });
    let built = step(&mut banks, 0.6);
    let places = (24..=50).flat_map(|r| (8..120).step_by(3).map(move |c| (c, r)));
    let bare = places.filter(|&(c, r)| over(&built, c, r) == f32::MIN);
    let (bare, all) = (bare.count(), 27 * 38);
    assert!(6 * bare < all, "{bare} of {all} bare");

    // Beds that differ: massive ones hold a good part of the hill, thin runs lie
    // between them, and a thin bed parts more often than a massive one.
    let laid = |contrast: f32| {
        let built = rocky(&mut hill(1.1), 0.0, contrast);
        // Of each bed: its least and most height in the pile, how much of its
        // face looks along the hill and how much out of it.
        let mut beds = std::collections::BTreeMap::new();
        for m in &built.faces {
            for t in m.indices.as_chunks::<3>().0 {
                let v = t.map(|v| Vec3::from(m.positions[v as usize]));
                let n = 0.5 * (v[1] - v[0]).cross(v[2] - v[0]);
                let on =
                    beds.entry(m.beds[t[0] as usize])
                        .or_insert([f32::MAX, f32::MIN, 0.0, 0.0]);
                for q in v {
                    let level = strata.level(f64::from(q.x), f64::from(q.z), q.y) as f32;
                    (on[0], on[1]) = (on[0].min(level), on[1].max(level));
                }
                on[if n.x.abs() > 0.8 * n.length() { 2 } else { 3 }] +=
                    if n.y.abs() < 0.5 * n.length() {
                        n.length()
                    } else {
                        0.0
                    };
            }
        }
        let all: f32 = beds.values().map(|b: &[f32; 4]| b[1] - b[0]).sum();
        // The share of the pile in beds so thick, and how much of their faces
        // are the sides of joints.
        let of = |least: f32, most: f32| {
            let some: Vec<_> = (beds.values())
                .filter(|b| (least..most).contains(&((b[1] - b[0]) / bed)))
                .collect();
            let sum = |f: &dyn Fn(&[f32; 4]) -> f32| some.iter().map(|b| f(b)).sum::<f32>();
            (
                sum(&|b| b[1] - b[0]) / all,
                sum(&|b| b[2]) / sum(&|b| b[3]).max(1e-6),
            )
        };
        [of(2.5, 9.0), of(0.0, 1.0)]
    };
    let [[thick, _], [massive, thin]] = [laid(0.0), laid(1.0)];
    assert!(massive.0 > 2.0 * thick.0, "{thick:?} {massive:?}");
    assert!(thin.0 > 0.15, "{thin:?}");
    assert!(thin.1 > 2.0 * massive.1, "{massive:?} {thin:?}");
}

/// Where a ledge steepens for a few metres a fall line walks on over it and
/// up the hill behind; the wall under it keeps to the ledge's height there.
#[test]
fn a_cliff_grows_no_fin_where_its_ledge_steepens() {
    use og_worldgen::cliffs::{Cliffs, cliffs};
    let region = Region {
        start: [0, 0],
        size: [97, 81],
        halo: 0,
    };
    let (ledge, step) = (10.0f32, 0.5f32);
    let mut field = og_worldgen::Field::from_fn(region, |c, r| {
        // A scarp of 2 in 1, six metres of ledge and the hill behind. The wall
        // looks for its top where the ground eases below half of 50 degrees.
        let x = c as f32 * step - 10.0;
        let ease = if (38..=42).contains(&r) { 0.65 } else { 0.5 };
        let on = (x - 0.5 * ledge).clamp(0.0, 6.0);
        let behind = (x - 0.5 * ledge - 6.0).clamp(0.0, 8.0);
        (2.0 * x).clamp(0.0, ledge) + ease * on + 2.0 * behind
    });
    let built = cliffs(
        &Lattice {
            spacing: [f64::from(step); 2],
        },
        &mut field,
        &vec![false; region.len()],
        Default::default(),
        &Cliffs {
            strata: Default::default(),
            slope: 50.0,
            height: 4.0,
            step: 0.4,
            relief: 0.5,
            bed: 0.7,
            hard: 0.5,
            joint: 1.4,
            batter: 8.0,
            ledges: None,
            talus: 0.2,
            layer: None,
            apron: None,
            rock: Default::default(),
            seed: 7,
        },
    )
    .unwrap();
    // The scarp's own wall, not the one on the hill behind.
    let mut tops = Vec::new();
    for face in &built.faces {
        let low = face.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let high = face.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        if low < 2.0 {
            tops.push(high);
        }
    }
    assert!(!tops.is_empty());
    assert!(tops.iter().all(|&y| y < ledge + 4.0), "tops {tops:?}");
}

/// Both sides of a narrow ridge are cliffs, and each has cut the ground the
/// other backs on: its rock runs back over the ridge and not out through it.
#[test]
fn a_narrow_ridge_between_cliffs_stays_whole() {
    use og_core::glam::Vec3;
    use og_worldgen::cliffs::{Cliffs, cliffs};
    let region = Region {
        start: [0, 0],
        size: [161, 129],
        halo: 0,
    };
    let step = 0.25f32;
    let hill = |x: f32, z: f32| {
        let bend = 20.0 + 1.5 * og_core::math::sin_cos(z * 0.3).0;
        (12.0 - 2.5 * ((x - bend).abs() - 1.2).max(0.0)).max(0.0)
    };
    for seed in 0..16 {
        let mut field =
            og_worldgen::Field::from_fn(region, |c, r| hill(c as f32 * step, r as f32 * step));
        let built = cliffs(
            &Lattice {
                spacing: [f64::from(step); 2],
            },
            &mut field,
            &vec![false; region.len()],
            Default::default(),
            &Cliffs {
                strata: Default::default(),
                slope: 50.0,
                height: 4.0,
                step: 0.4,
                relief: 0.5,
                bed: 0.7,
                hard: 0.5,
                joint: 1.4,
                batter: 8.0,
                ledges: None,
                talus: 0.0,
                layer: None,
                apron: None,
                rock: Default::default(),
                seed,
            },
        )
        .unwrap();
        // No edge of a face itself is so long: these run back from its crest.
        let mut fall = 0.0f32;
        for face in &built.faces {
            for t in face.indices.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|v| Vec3::from(face.positions[v as usize]));
                let long = a.distance(b).max(b.distance(c)).max(c.distance(a)) > 1.5;
                if long && (6.0..26.0).contains(&a.z) {
                    fall = fall.max(a.y.max(b.y).max(c.y) - a.y.min(b.y).min(c.y));
                }
            }
        }
        // A crest's blocks fall and its covers with them, but none runs down
        // the ground the other cliff has cut.
        assert!(fall < 3.0, "a cover falls {fall} m, seed {seed}");
    }
}

/// Dunes climb gently up the wind and fall down it no steeper than sand lies,
/// leave ground bare between them, less of it the more sand there is, and lie
/// and paint only where their mask has them.
#[test]
fn dunes_face_down_the_wind_and_keep_to_their_ground() {
    use og_worldgen::edit::{Area, Mask, Shape};
    use og_worldgen::graph::NoStore;
    use og_worldgen::terrain::{Dunes, Recipe, Source, Step};
    const N: usize = 401;
    let made = |azimuth: f32, sand: f32, mask: Option<Mask>| {
        Recipe {
            columns: N as u32,
            rows: N as u32,
            size: [400.0; 2],
            seed: 1,
            sea: None,
            source: Source::Heights(vec![3.0; N * N].into()),
            control: None,
            holes: None,
            steps: vec![Step::Dunes(Dunes {
                height: 8.0,
                wavelength: 90.0,
                azimuth,
                sand,
                seed: 5,
                mask,
                layer: Some(2),
            })],
        }
        .run(&mut NoStore, &mut |_, _| {})
        .unwrap()
    };
    // To +x, then to +z: how steep it rises and falls on the way.
    for (azimuth, on) in [(90.0, 1), (180.0, N)] {
        let h = made(azimuth, 0.6, None).heights;
        let way = |i: usize| h[i + on] - h[i];
        let along = (0..N * (N - 1)).filter(|i| i % N < N - 1).map(way);
        let (rise, fall) = along.fold((0.0f32, 0.0f32), |m, v| (m.0.max(v), m.1.max(-v)));
        assert!(rise < 0.32 && fall > 0.5 && fall < 0.72, "{rise} {fall}");
    }
    let bare = |sand: f32| {
        let h = made(90.0, sand, None).heights;
        h.iter().filter(|&&h| h < 3.05).count() as f32 / (N * N) as f32
    };
    let [little, much] = [0.1, 0.9].map(bare);
    assert!(little > 0.5 && much < 0.35, "bare {little}, {much}");
    let west = Mask {
        areas: vec![Area {
            shape: Shape::Polygon {
                points: vec![
                    [-210.0, -210.0],
                    [0.0, -210.0],
                    [0.0, 210.0],
                    [-210.0, 210.0],
                ],
            },
            falloff: 0.0,
        }],
        ..Mask::default()
    };
    let half = made(90.0, 0.9, Some(west));
    let control = half.control.expect("its paint");
    for (i, h) in half.heights.iter().enumerate() {
        let sand = control[4 * i + 2];
        match i % N > 201 {
            true => assert!(*h == 3.0 && sand == 0, "sand past its mask"),
            false => assert!(*h < 3.5 || sand > 250, "{sand} on {h}"),
        }
    }
}

/// A table mountain's wall goes all the way round it: nowhere is it let down
/// to the ground because its line begins there, nor where a gully parts it.
#[test]
fn a_table_mountain_has_a_wall_all_round() {
    use og_worldgen::cliffs::{Cliffs, cliffs};
    let region = Region {
        start: [0, 0],
        size: [161, 161],
        halo: 0,
    };
    let step = 0.5f32;
    for seed in 0..4 {
        let mut field = og_worldgen::Field::from_fn(region, |c, r| {
            let (x, z) = (c as f32 * step - 40.0, r as f32 * step - 40.0);
            (18.0 - 2.5 * ((x * x + z * z).sqrt() - 24.0)).clamp(0.0, 18.0)
        });
        let built = cliffs(
            &Lattice {
                spacing: [f64::from(step); 2],
            },
            &mut field,
            &vec![false; region.len()],
            Default::default(),
            &Cliffs {
                strata: Default::default(),
                slope: 50.0,
                height: 4.0,
                step: 0.5,
                relief: 0.5,
                bed: 0.9,
                hard: 0.5,
                joint: 1.6,
                batter: 8.0,
                ledges: None,
                talus: 0.1,
                layer: None,
                apron: None,
                rock: Default::default(),
                seed,
            },
        )
        .unwrap();
        // How high its rock reaches on each bearing.
        let mut tops = [0.0f32; 36];
        for face in built.faces.iter().filter(|f| !f.ground) {
            for &[x, y, z] in &face.positions {
                let bearing = og_core::math::atan2(z - 40.0, x - 40.0).to_degrees() + 180.0;
                let top = &mut tops[(bearing / 10.0) as usize % 36];
                *top = top.max(y);
            }
        }
        assert!(
            tops.iter().all(|&y| y > 14.0),
            "seed {seed}: {tops:?} of 18 m"
        );
    }
}

/// A gully that comes down through a scarp stays open: the walls end at its
/// floor. What lies level behind their crests is the hill's own ground.
#[test]
fn a_gully_runs_out_between_two_cliffs() {
    use og_core::glam::Vec3;
    use og_worldgen::cliffs::{Cliffs, cliffs};
    let region = Region {
        start: [0, 0],
        size: [161, 121],
        halo: 0,
    };
    let step = 0.5f32;
    // The scarp drops 20 m from z = 30. The gully starts behind it at a wall of
    // its own, which joins its two sides; from there, z = 14, its floor falls a
    // little too gently for a cliff.
    let floor = |z: f32| (13.0 - (z - 14.0).min(3.0 * (z - 14.0))).clamp(0.0, 20.0);
    let hill = |x: f32, z: f32| {
        let scarp = (20.0 - 2.5 * (z - 30.0)).clamp(0.0, 20.0);
        scarp.min(floor(z) + 2.5 * (x - 40.0).abs())
    };
    for seed in 0..8 {
        let mut field =
            og_worldgen::Field::from_fn(region, |c, r| hill(c as f32 * step, r as f32 * step));
        let built = cliffs(
            &Lattice {
                spacing: [f64::from(step); 2],
            },
            &mut field,
            &vec![false; region.len()],
            Default::default(),
            &Cliffs {
                strata: Default::default(),
                slope: 50.0,
                height: 4.0,
                step: 0.5,
                relief: 0.5,
                bed: 0.7,
                hard: 0.5,
                joint: 1.4,
                batter: 8.0,
                ledges: None,
                talus: 0.0,
                layer: None,
                apron: None,
                rock: Default::default(),
                seed,
            },
        )
        .unwrap();
        let (mut dam, mut ground) = (0.0f32, 0);
        for face in &built.faces {
            ground += usize::from(face.ground);
            for t in face.indices.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|v| Vec3::from(face.positions[v as usize]));
                let mid = (a + b + c) / 3.0;
                if (mid.x - 40.0).abs() < 0.5 {
                    dam = dam.max(mid.y - floor(mid.z));
                }
            }
        }
        assert!(
            dam < 2.0,
            "rock {dam} m over the gully's floor, seed {seed}"
        );
        assert!(ground > 0, "no ground behind the crests, seed {seed}");
    }
}

/// The hill behind a cliff may end with the terrain: so does the rock laid
/// back over the crest.
#[test]
fn a_crests_cover_ends_with_the_terrain() {
    use og_worldgen::cliffs::{Cliffs, cliffs};
    let region = Region {
        start: [0, 0],
        size: [81, 97],
        halo: 0,
    };
    let step = 0.25f32;
    let mut field = og_worldgen::Field::from_fn(region, |c, _| {
        (3.0 * (c as f32 * step - 15.5)).clamp(0.0, 9.0)
    });
    let built = cliffs(
        &Lattice {
            spacing: [f64::from(step); 2],
        },
        &mut field,
        &vec![false; region.len()],
        Default::default(),
        &Cliffs {
            strata: Default::default(),
            slope: 50.0,
            height: 4.0,
            step: 0.4,
            relief: 0.5,
            bed: 0.7,
            hard: 0.5,
            joint: 1.4,
            batter: 8.0,
            ledges: None,
            talus: 0.0,
            layer: None,
            apron: None,
            rock: Default::default(),
            seed: 7,
        },
    )
    .unwrap();
    assert!(!built.faces.is_empty());
    let far = (built.faces.iter())
        .flat_map(|face| &face.positions)
        .fold(0.0f32, |far, p| far.max(p[0]));
    assert!(far <= 20.01, "rock out to {far} m of 20");
}

/// The ground a cliff cuts and fills follows it from one of its stations to
/// the next, however far apart they are: no step runs back up the hill, nor
/// out over the apron, between two of them.
#[test]
fn the_ground_about_a_cliff_does_not_step_between_its_stations() {
    use og_worldgen::cliffs::{Cliffs, cliffs};
    let region = Region {
        start: [0, 0],
        size: [161, 161],
        halo: 0,
    };
    // A bay in a scarp whose top rises and falls along it under the hill.
    let hill = |c: f32, r: f32| {
        let up = c - 60.0 - 0.006 * (r - 80.0) * (r - 80.0);
        let top = 20.0 + 4.0 * og_core::math::sin_cos(r / 12.0).0;
        (2.0 * up).clamp(0.0, top) + 0.55 * (up - 0.5 * top).max(0.0)
    };
    let before = og_worldgen::Field::from_fn(region, |c, r| hill(c as f32, r as f32));
    let mut after = before.clone();
    let built = cliffs(
        &Lattice { spacing: [1.0; 2] },
        &mut after,
        &vec![false; region.len()],
        Default::default(),
        &Cliffs {
            strata: Default::default(),
            slope: 50.0,
            height: 6.0,
            step: 6.0,
            relief: 1.0,
            bed: 4.0,
            hard: 0.5,
            joint: 8.0,
            batter: 9.0,
            ledges: None,
            talus: 0.4,
            layer: None,
            apron: None,
            rock: Default::default(),
            seed: 7,
        },
    )
    .unwrap();
    assert!(!built.faces.is_empty());
    let w = region.columns();
    let moved = |c: usize, r: usize| after.data[r * w + c] - before.data[r * w + c];
    // Along the strike, clear of the wall and of the scarp's two ends.
    let (mut cut, mut worst) = (0, 0.0f32);
    for r in 40..120 {
        let line = 60.0 + 0.006 * (r as f32 - 80.0) * (r as f32 - 80.0);
        for c in 1..w - 1 {
            let off = c as f32 - line;
            if (0.0..14.0).contains(&off) {
                continue;
            }
            let bend = moved(c, r - 1) - 2.0 * moved(c, r) + moved(c, r + 1);
            cut += usize::from(moved(c, r).abs() > 0.5);
            worst = worst.max(bend.abs());
        }
    }
    assert!(cut > 200, "only {cut} samples moved");
    assert!(worst < 2.0, "the ground steps {worst} m");
}

/// The scree under a high cliff lies where it can rest, and ribs of the hill
/// it was cut from stand out of it.
#[test]
fn ribs_of_rock_stand_out_of_a_high_cliffs_apron() {
    use og_worldgen::cliffs::{Cliffs, cliffs};
    let region = Region {
        start: [0, 0],
        size: [201, 961],
        halo: 0,
    };
    // 120 m at 60 degrees between two levels.
    let before =
        og_worldgen::Field::from_fn(region, |c, _| (1.732 * (c as f32 - 60.0)).clamp(0.0, 120.0));
    let mut after = before.clone();
    let built = cliffs(
        &Lattice { spacing: [1.0; 2] },
        &mut after,
        &vec![false; region.len()],
        Default::default(),
        &Cliffs {
            strata: Default::default(),
            slope: 50.0,
            height: 16.0,
            step: 6.0,
            relief: 1.0,
            bed: 6.0,
            hard: 0.5,
            joint: 12.0,
            batter: 9.0,
            ledges: None,
            talus: 0.25,
            layer: None,
            apron: None,
            rock: Default::default(),
            seed: 7,
        },
    )
    .unwrap();
    let w = region.columns();
    // Where the hill was cut down to the apron, clear of its ends and its wall.
    let (mut scree, mut rock) = (0, 0);
    for r in 200..760 {
        for c in 64..80 {
            let i = r * w + c;
            assert!(after.data[i] <= before.data[i] + 1e-3, "filled at {c}, {r}");
            if before.data[i] - after.data[i] < 1.0 {
                continue;
            }
            let x = 0.5 * (after.data[i + 1] - after.data[i - 1]);
            let z = 0.5 * (after.data[i + w] - after.data[i - w]);
            let slope = og_core::math::atan((x * x + z * z).sqrt()).to_degrees();
            if built.aprons[i] > 0.5 {
                scree += 1;
                assert!(slope < 42.0, "scree on {slope} degrees at {c}, {r}");
            }
            rock += usize::from(slope > 44.0 && built.aprons[i] < 0.1);
        }
    }
    assert!(scree > 1500, "scree on {scree} samples");
    assert!(rock > 150, "rock on {rock} samples");

    // Each is a ridge, none a cone alone. The hill is alike all along, so the
    // scree at each distance from the cliff lies as high as the lowest there.
    let mut raised = std::collections::BTreeSet::new();
    for c in 62..100 {
        let low = (200..760)
            .map(|r| after.data[r * w + c])
            .fold(f32::MAX, f32::min);
        raised.extend(
            (200..760)
                .filter(|r| after.data[r * w + c] > low + 0.6)
                .map(|r| (c, r)),
        );
    }
    let mut ribs = 0;
    while let Some(first) = raised.pop_first() {
        let mut rib = vec![first];
        let mut k = 0;
        while k < rib.len() {
            let (c, r) = rib[k];
            for at in (c - 1..c + 2).flat_map(|c| (r - 1..r + 2).map(move |r| (c, r))) {
                if raised.remove(&at) {
                    rib.push(at);
                }
            }
            k += 1;
        }
        // What runs on past the stretch looked at is not whole.
        if rib.iter().any(|&(_, r)| r == 200 || r == 759) {
            continue;
        }
        let far = |a: &(usize, usize), b: &(usize, usize)| {
            let (x, z) = (a.0.abs_diff(b.0) as f32, a.1.abs_diff(b.1) as f32);
            (x * x + z * z).sqrt()
        };
        let long = (rib.iter().flat_map(|a| rib.iter().map(|b| far(a, b)))).fold(0.0, f32::max);
        assert!(long > 9.0, "a cone {long} m across at {first:?}");
        ribs += 1;
    }
    assert!(ribs > 0);
}

/// The rock laid back over a crest is level, the taller scarp that stands on
/// behind it is not: what shows of that keeps its own slope.
#[test]
fn a_scarp_behind_a_crest_is_not_level() {
    use og_core::glam::Vec3;
    use og_worldgen::cliffs::{Cliffs, cliffs};
    let region = Region {
        start: [0, 0],
        size: [97, 97],
        halo: 0,
    };
    let step = 0.25f32;
    // A cliff of 5 m that is 11 m high beyond a corner of its crest.
    let hill = |x: f32, z: f32| {
        let up = x - 8.0 - og_core::math::sin_cos(z * 0.5).0;
        (3.0 * up).clamp(0.0, 5.0 + (6.0 * (z - 12.0)).clamp(0.0, 6.0))
    };
    let mut field =
        og_worldgen::Field::from_fn(region, |c, r| hill(c as f32 * step, r as f32 * step));
    let built = cliffs(
        &Lattice {
            spacing: [f64::from(step); 2],
        },
        &mut field,
        &vec![false; region.len()],
        Default::default(),
        &Cliffs {
            strata: Default::default(),
            slope: 55.0,
            height: 4.0,
            step: 0.4,
            relief: 0.5,
            bed: 0.7,
            hard: 0.5,
            joint: 1.4,
            batter: 8.0,
            ledges: None,
            talus: 0.0,
            layer: None,
            apron: None,
            rock: Default::default(),
            seed: 7,
        },
    )
    .unwrap();
    let covered = |x: f32, y: f32, z: f32| {
        built.faces.iter().any(|face| {
            face.indices.as_chunks::<3>().0.iter().any(|t| {
                let [a, b, c] = t.map(|v| Vec3::from(face.positions[v as usize]));
                let side = |a: Vec3, b: Vec3| (b.x - a.x) * (z - a.z) - (b.z - a.z) * (x - a.x);
                let sides = [side(a, b), side(b, c), side(c, a)];
                a.y.max(b.y).max(c.y) > y
                    && (sides.iter().all(|&v| v >= 0.0) || sides.iter().all(|&v| v <= 0.0))
            })
        })
    };
    let (mut open, mut level) = (0, 0);
    for r in 1..region.rows() {
        for c in 1..region.columns() {
            let i = r * region.columns() + c;
            for (j, dx, dz) in [(i - 1, 0.5, 0.0), (i - region.columns(), 0.0, 0.5)] {
                let (a, b) = (field.data[i], field.data[j]);
                let (x, z) = ((c as f32 - dx) * step, (r as f32 - dz) * step);
                let top = if a > b { i } else { j };
                let [tx, tz] = [top % region.columns(), top / region.columns()];
                if (a - b).abs() > 1.0
                    && !covered(x, 0.5 * (a + b), z)
                    && !covered(tx as f32 * step, a.max(b), tz as f32 * step)
                {
                    open += 1;
                    level += usize::from(built.walls[top] == 0.0);
                }
            }
        }
    }
    assert!(open > 10, "{open} steps lie open");
    assert_eq!(level, 0, "of {open} open steps");
}

/// What rock a cliff is of is the author's to say. Each number does what it
/// says by itself, and the wall stays whole at the ends of its range.
#[test]
fn a_cliffs_rock_follows_its_numbers() {
    use og_core::glam::Vec3;
    use og_worldgen::cliffs::{CliffMesh, Cliffs, Rock, cliffs};
    let region = Region {
        start: [0, 0],
        size: [65, 81],
        halo: 0,
    };
    let sized = |rock: Rock, bed: f32, joint: f32| -> CliffMesh {
        let mut field = og_worldgen::Field::from_fn(region, |c, _| {
            20.0 - 9.0 * ((c as f32 * 0.5 - 14.0) / 3.0).clamp(0.0, 1.0)
        });
        let built = cliffs(
            &Lattice { spacing: [0.5; 2] },
            &mut field,
            &vec![false; region.len()],
            Default::default(),
            &Cliffs {
                strata: Default::default(),
                slope: 50.0,
                height: 4.0,
                step: 0.5,
                relief: 0.8,
                bed,
                hard: 0.5,
                joint,
                batter: 8.0,
                ledges: None,
                talus: 0.0,
                layer: None,
                apron: None,
                rock,
                seed: 9,
            },
        );
        let mut faces = built.unwrap().faces;
        faces.retain(|f| !f.ground);
        assert_eq!(faces.len(), 1);
        let m = faces.remove(0);
        let finite = |v: &[f32; 3]| v.iter().all(|v| v.is_finite());
        assert!(m.positions.iter().chain(&m.normals).all(finite), "{rock:?}");
        assert_eq!(pinholes(&m), 0, "{rock:?}");
        let used: std::collections::BTreeSet<_> = m.indices.iter().collect();
        assert_eq!(used.len(), m.positions.len(), "{rock:?}");
        m
    };
    let build = |rock: Rock| sized(rock, 1.4, 2.0);
    // Massive beds and thin ones tile the wall as well.
    let apart = sized(
        Rock {
            contrast: 1.0,
            ..Default::default()
        },
        0.4,
        2.0,
    );
    assert!(apart.beds.len() > 100);
    // The area of the wall, and what of it lies more than a little askew of
    // the way out of it, to either side and up or down.
    let askew = |m: &CliffMesh| {
        let (mut all, mut aside, mut level) = (0.0, 0.0, 0.0);
        for t in m.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|v| Vec3::from(m.positions[v as usize]));
            let n = 0.5 * (b - a).cross(c - a);
            let turned = |k: f32| {
                if k.abs() > 0.2 * n.length() {
                    n.length()
                } else {
                    0.0
                }
            };
            all += n.length();
            aside += turned(n.z);
            level += turned(n.y);
        }
        [aside / all, level / all]
    };
    // The length of its sharp edges: where two triangles share a place but
    // not a normal.
    let sharp = |m: &CliffMesh| {
        let mut beside = std::collections::BTreeMap::new();
        let mut long = 0.0;
        for t in m.indices.as_chunks::<3>().0 {
            for k in 0..3 {
                let [a, b] = [t[k], t[(k + 1) % 3]].map(|v| v as usize);
                let key = |v: usize| m.positions[v].map(f32::to_bits);
                let ns = [a, b].map(|v| Vec3::from(m.normals[v]));
                beside.insert((key(a), key(b)), ns);
                if let Some(&[nb, na]) = beside.get(&(key(b), key(a)))
                    && ns[0].dot(na).max(ns[1].dot(nb)) < 0.8
                {
                    long += Vec3::from(m.positions[a]).distance(m.positions[b].into());
                }
            }
        }
        long
    };
    let of = |set: &dyn Fn(&mut Rock)| {
        let mut rock = Rock::default();
        set(&mut rock);
        build(rock)
    };
    // Beds half as thick are twice as many, and cost no more than that.
    let [thick, thin] = [0.36, 0.18].map(|bed| sized(Rock::default(), bed, 2.0).indices.len() / 3);
    assert!(thin < 3 * thick, "beds: {thick} triangles to {thin}");
    let [whole, rubble] = [0.0, 1.0].map(|v| sharp(&of(&|r| r.fracture = v)));
    assert!(rubble > 1.4 * whole, "fracture: {whole} to {rubble}");
    let [square, bent] = [0.0, 1.0].map(|v| askew(&of(&|r| r.disorder = v))[0]);
    assert!(bent > 1.2 * square, "disorder: {square} to {bent}");
    let [broken, worn] = [0.0, 0.5].map(|v| sharp(&of(&|r| r.wear = v)));
    assert!(worn < 0.7 * broken, "wear: {broken} to {worn}");
    // Rock of three times the size wears as round at the same number.
    let [broken, worn] = [0.0, 0.2].map(|v| {
        let mut rock = Rock {
            fracture: 0.0,
            etch: 0.0,
            ..Rock::default()
        };
        rock.wear = v;
        sharp(&sized(rock, 4.2, 6.0))
    });
    assert!(
        worn < 0.7 * broken,
        "wear of thick rock: {broken} to {worn}"
    );
    let [thin, thick] = [0.15, 3.0].map(|v| sharp(&of(&|r| r.lamina = v)));
    assert!(thin > 1.2 * thick, "lamina: {thin} to {thick}");
    let [plain, etched] = [0.0, 1.0].map(|v| askew(&of(&|r| r.etch = v))[1]);
    assert!(etched > 1.05 * plain, "etch: {plain} to {etched}");
    let [flat, swollen] = [0.0, 0.5].map(|v| askew(&of(&|r| r.swell = v))[0]);
    assert!(swollen > 1.2 * flat, "swell: {flat} to {swollen}");
}

/// A straight scarp along z whose beds dip along it: the rock is drawn by its
/// height in the pile, stands out where the pile is hard, and steps at faults.
/// Water that seeps from a cliff's beds wets the rock under them and stains
/// it, and how many threads reckon it makes no difference.
#[test]
fn a_cliff_ages_by_the_water_that_seeps_and_runs_down_it() {
    use og_worldgen::cliffs::{
        CliffMesh, Cliffs,
        ageing::{Ageing, age},
        cliffs,
    };
    use og_worldgen::weathering::Weathering;
    let region = Region {
        start: [0, 0],
        size: [81, 161],
        halo: 0,
    };
    let mut field = og_worldgen::Field::from_fn(region, |c, _| {
        12. * (1. - ((c as f32 * 0.5 - 20.) / 4.).clamp(0., 1.))
    });
    let built = cliffs(
        &Lattice { spacing: [0.5; 2] },
        &mut field,
        &vec![false; region.len()],
        Default::default(),
        &Cliffs {
            slope: 50.,
            height: 4.,
            step: 0.5,
            relief: 0.6,
            bed: 0.8,
            joint: 2.,
            ..fall_rock(3)
        },
    )
    .unwrap();
    let rock = (built.faces.iter())
        .max_by_key(|m| m.indices.len())
        .unwrap();
    let climate = |rain: f32, seep: f32| Ageing {
        seep,
        weathering: Weathering {
            seed: 3,
            years: 50.,
            latitude: 45.,
            azimuth: 90.,
            rain,
            slant: Default::default(),
            ground: 0.,
            splash: 0.,
            fade: 40.,
            rust: 0.,
            stain: 25.,
            moss: 30.,
            moss_cover: 1.,
            patch: 1.,
            patchiness: 0.,
        },
    };
    let share = |m: &CliffMesh, aged: &[[u8; 4]], what: usize, low: f32, high: f32| {
        let on = (m.positions.iter().zip(aged)).filter(|(p, _)| (low..high).contains(&p[1]));
        let (sum, n) = on.fold((0., 0), |(sum, n), (_, a)| {
            (sum + f32::from(a[what]), n + 1)
        });
        sum / (255. * n as f32)
    };
    let [wet, stained] = [0, 1];
    let dry = age(rock, None, &climate(0.5, 0.)).unwrap();
    assert_eq!(dry.len(), rock.positions.len());
    assert!(dry.iter().all(|a| a[wet] == 0));
    // It seeps with no rain at all, though what stains is the climate's pace.
    let desert = age(rock, None, &climate(0., 1.)).unwrap();
    let seeps = age(rock, None, &climate(0.5, 1.)).unwrap();
    for (d, s) in desert.iter().zip(&seeps) {
        assert_eq!(d[wet], s[wet]);
    }
    let [low, high] = [(1., 4.), (9.5, 12.)].map(|(a, b)| share(rock, &seeps, wet, a, b));
    assert!(
        low > 0.1 && low > 1.5 * high,
        "wet {low} below, {high} at the top"
    );
    let [with, without] = [&seeps, &dry].map(|a| share(rock, a, stained, 1., 4.));
    assert!(with > without + 0.05, "stained {with}, dry {without}");
    let alone = og_lanes::with_enabled(false, || age(rock, None, &climate(0.5, 1.)).unwrap());
    assert_eq!(alone, seeps);
}

#[test]
fn a_cliffs_beds_lie_as_the_strata_do() {
    use og_worldgen::cliffs::{Cliffs, Rock, cliffs};
    use og_worldgen::strata::Strata;
    let region = Region {
        start: [0, 0],
        size: [97, 241],
        halo: 0,
    };
    // Each vertex: how far along the strike, how far out, how high it stands
    // and how high in the pile it says it is.
    let wall = |strata: Strata, seed: u32| -> Vec<[f32; 4]> {
        let mut field = og_worldgen::Field::from_fn(region, |c, _| {
            14. * (1. - ((c as f32 * 0.5 - 20.) / 5.).clamp(0., 1.))
        });
        let built = cliffs(
            &Lattice { spacing: [0.5; 2] },
            &mut field,
            &vec![false; region.len()],
            Default::default(),
            &Cliffs {
                slope: 50.,
                height: 4.,
                step: 0.5,
                relief: 1.,
                bed: 0.8,
                hard: 0.6,
                joint: 2.,
                batter: 0.,
                ledges: None,
                talus: 0.,
                layer: None,
                apron: None,
                // Square blocks, so a place in the pile has one height.
                rock: Rock {
                    fracture: 0.,
                    disorder: 0.,
                    wear: 0.,
                    etch: 0.,
                    swell: 0.,
                    ..Rock::default()
                },
                strata,
                seed,
            },
        )
        .unwrap();
        let all = built
            .faces
            .iter()
            .flat_map(|m| m.positions.iter().zip(&m.uvs));
        all.map(|(p, uv)| [p[2], p[0], p[1], uv[1]])
            // Clear of the ends, the foot and the crest.
            .filter(|v| (25. ..95.).contains(&v[0]) && (2. ..9.).contains(&v[2]))
            .collect()
    };
    let dipping = Strata {
        thickness: 5.,
        hard: 0.5,
        dip: 12.,
        // Down towards +z, the way the scarp runs.
        azimuth: 90.,
        cliff: 80.,
        ..Strata::default()
    };
    let at = wall(dipping, 3);
    assert!(at.len() > 1000, "{} vertices", at.len());
    let (sin, cos) = og_core::math::sin_cos(12f32.to_radians());
    let tan = sin / cos;
    for [z, _, y, pile] in &at {
        assert!(
            (pile - (y + tan * z)).abs() < 0.15,
            "{pile} at {y} up, {z} along"
        );
    }
    // The upper half of every five metres of the pile is hard. How far back
    // the rock stands from where it would in a pile alike throughout:
    let mean = |at: &[[f32; 4]], hard: bool| {
        let of = at.iter().filter(|[z, _, y, _]| {
            let f = ((y + tan * z) / 5.).rem_euclid(1.);
            if hard {
                (0.6..0.9).contains(&f)
            } else {
                (0.1..0.4).contains(&f)
            }
        });
        let (sum, n) = of.fold((0., 0), |(sum, n), v| (sum + v[1], n + 1));
        sum / n as f32
    };
    let uniform = Strata {
        thickness: 0.,
        ..dipping
    };
    // On the mean of four walls, as one may break much in one place.
    let walls: Vec<_> = (1..5)
        .map(|seed| (wall(uniform, seed), wall(dipping, seed)))
        .collect();
    let back = [true, false].map(|hard| {
        let each = walls
            .iter()
            .map(|(even, at)| mean(even, hard) - mean(at, hard));
        each.sum::<f32>() / walls.len() as f32
    });
    // A hard bed goes back a little too: it reaches no further out than what
    // it rests on can bear.
    let [hard, soft] = back;
    assert!(soft > 0.2 && soft > 3. * hard, "hard {hard}, soft {soft}");

    // Level beds broken by faults: all of a block has sunk alike, and its
    // neighbours by something else, never more than the throw between them.
    let faulted = Strata {
        dip: 0.,
        faults: 15.,
        throw: 3.,
        ..dipping
    };
    let broken = wall(faulted, 3);
    let mut sunk: Vec<[f32; 2]> = broken.iter().map(|v| [v[0], v[3] - v[2]]).collect();
    sunk.sort_by(|a, b| a[0].total_cmp(&b[0]));
    // The middle one of every two metres of the strike.
    let steps: Vec<f32> = (13..47)
        .map(|k| {
            let from = 2. * k as f32;
            let mut on: Vec<f32> = (sunk.iter())
                .filter(|v| (from..from + 2.).contains(&v[0]))
                .map(|v| v[1])
                .collect();
            on.sort_by(f32::total_cmp);
            on[on.len() / 2]
        })
        .collect();
    let faults = steps
        .windows(2)
        .filter(|w| (w[1] - w[0]).abs() > 0.5)
        .count();
    let still = steps
        .windows(2)
        .filter(|w| (w[1] - w[0]).abs() < 0.05)
        .count();
    assert!(
        (2..=8).contains(&faults),
        "{faults} faults in 68 m: {steps:?}"
    );
    assert!(faults + still >= steps.len() - 3, "{steps:?}");
    assert!(
        steps.windows(2).all(|w| (w[1] - w[0]).abs() < 3.1),
        "{steps:?}"
    );
}

/// Stages one after another give a terrain several rocks, each on its own
/// ground: a scarp that lies in one stage's from end to end is the one that
/// stage alone would make, and one that runs across two is cut between them,
/// the rock of both coming down into the slope there.
#[test]
fn cliffs_stages_share_out_the_ground() {
    use og_worldgen::cliffs::{CliffMesh, Cliffs, Rock};
    use og_worldgen::edit::{Area, Mask, Shape};
    use og_worldgen::graph::NoStore;
    use og_worldgen::terrain::{Generated, Recipe, Source, Step};
    let (columns, rows) = (81usize, 97usize);
    // Two scarps end to end with a gentle slope between them, and a third
    // behind that runs on past both.
    let heights: Vec<f32> = (0..columns * rows)
        .map(|i| {
            let (x, z) = ((i % columns) as f32 * 0.5, (i / columns) as f32 * 0.5);
            let gentle = 1.0 - (((z - 24.0).abs() - 3.0) / 3.0).clamp(0.0, 1.0);
            let near = 8.0 * ((x - 8.0) / (3.0 + 12.0 * gentle)).clamp(0.0, 1.0);
            near + 9.0 * ((x - 26.0) / 3.0).clamp(0.0, 1.0)
        })
        .collect();
    let rock = |fracture: f32| Cliffs {
        strata: Default::default(),
        slope: 50.0,
        height: 4.0,
        step: 0.5,
        relief: 0.8,
        bed: 1.4,
        hard: 0.5,
        joint: 2.0,
        batter: 8.0,
        ledges: None,
        talus: 0.1,
        layer: None,
        apron: None,
        rock: Rock {
            fracture,
            ..Rock::default()
        },
        seed: 9,
    };
    let run = |steps: Vec<Step>| -> Generated {
        Recipe {
            columns: columns as u32,
            rows: rows as u32,
            size: [40.0, 48.0],
            seed: 9,
            sea: None,
            source: Source::Heights(heights.clone().into()),
            control: None,
            holes: None,
            steps,
        }
        .run(&mut NoStore, &mut |_, _| {})
        .unwrap()
    };
    // The terrain towards -z, 26 of its 48 m, or all but that.
    let half = |invert: bool| Mask {
        areas: vec![Area {
            shape: Shape::Polygon {
                points: vec![[-21.0, -25.0], [21.0, -25.0], [21.0, 2.0], [-21.0, 2.0]],
            },
            falloff: 0.0,
        }],
        invert,
        ..Mask::default()
    };
    let sorted = |g: &Generated| {
        let mut faces = g.cliffs.clone();
        faces.retain(|f| !f.ground);
        // Whose stage each is differs by how many are listed.
        faces.iter_mut().for_each(|f| f.stage = None);
        faces.sort_by(|a, b| a.positions[0].partial_cmp(&b.positions[0]).unwrap());
        faces
    };
    let one = run(vec![Step::Cliffs(rock(0.5), None)]);
    let one = sorted(&one);
    assert_eq!(one.len(), 3);
    let along = |f: &CliffMesh| {
        let z = f.positions.iter().map(|p| p[2]);
        [
            z.clone().fold(f32::MAX, f32::min),
            z.fold(f32::MIN, f32::max),
        ]
    };
    let long = (one.iter())
        .position(|f| along(f)[1] - along(f)[0] > 40.0)
        .unwrap();
    let edge = 26.0;
    let two = run(vec![
        Step::Cliffs(rock(0.5), Some(half(false))),
        Step::Cliffs(rock(0.5), Some(half(true))),
    ]);
    let shared = sorted(&two);
    assert_eq!(shared.len(), 4);
    for (k, face) in one.iter().enumerate() {
        assert_eq!(shared.contains(face), k != long, "scarp {k}");
    }
    // The two parts of the third meet: either runs a few blocks past the edge,
    // stands there as high as anywhere, and the hill over them is whole.
    let reaches = |part: &CliffMesh| {
        (part.positions.iter())
            .filter(|p| (p[2] - edge).abs() < 0.5)
            .map(|p| p[1])
            .fold(f32::MIN, f32::max)
    };
    let parts = |of: &[CliffMesh]| -> Vec<CliffMesh> {
        of.iter().filter(|f| !one.contains(f)).cloned().collect()
    };
    for part in parts(&shared) {
        assert_eq!(pinholes(&part), 0);
        let [from, to] = along(&part);
        let past = (to - edge).min(edge - from);
        assert!((0.5..6.0).contains(&past), "{from} to {to}");
        // (Its topmost block is a whole one: up to two beds of 1.4 m under the brow.)
        assert!(reaches(&part) > 14.2, "{} m at the edge", reaches(&part));
    }
    for r in 40..64 {
        let hill = two.heights[r * columns + 64];
        assert!(hill > 16.0, "{hill} m over the brow in row {r}");
    }
    // Where the other stage has no cliff there, it is cut: its rock stands no
    // higher over the slope at the edge than half a bed.
    let alone = run(vec![
        Step::Cliffs(rock(0.5), Some(half(false))),
        Step::Cliffs(
            Cliffs {
                slope: 80.0,
                ..rock(0.5)
            },
            Some(half(true)),
        ),
    ]);
    let slope = |x: f32| 9.0 * ((x - 26.0) / 3.0).clamp(0.0, 1.0) + 8.0;
    let cut = parts(&sorted(&alone));
    assert_eq!(cut.len(), 1);
    let [_, to] = along(&cut[0]);
    assert!((to - edge).abs() < 2.0, "to {to}");
    let highest = (cut[0].positions.iter())
        .filter(|p| (p[2] - edge).abs() < 0.5)
        .map(|p| p[1] - slope(p[0]))
        .fold(f32::MIN, f32::max);
    assert!(highest < 0.7, "{highest} m over the slope at the cut");
    // A stage takes nothing an earlier one has built on, and the rest is its.
    let mixed = run(vec![
        Step::Cliffs(rock(0.5), Some(half(false))),
        Step::Cliffs(rock(0.5), None),
    ]);
    assert!(sorted(&mixed) == shared, "{} cliffs", mixed.cliffs.len());
    assert_eq!(two.faceless, [[0; 3]; 0]);
    // One with no scarp on its ground says how steep that is.
    let none = run(vec![
        Step::Cliffs(rock(0.5), None),
        Step::Cliffs(rock(0.0), None),
    ]);
    let [[stage, steep, own]] = none.faceless[..] else {
        panic!("{:?}", none.faceless)
    };
    assert!(
        stage == 1 && steep > 500 && own < steep / 10,
        "{steep} {own}"
    );
}

/// A broken-up mask keeps its areas beyond its reach and mixes them within
/// it, in features longer along its bearing than across it.
#[test]
fn breakup_moves_a_masks_outline_by_its_reach_along_its_bearing() {
    use og_worldgen::edit::{Area, Breakup, Mask, Shape};
    let n = 401usize;
    let region = Region {
        start: [0, 0],
        size: [n as u32, n as u32],
        halo: 0,
    };
    let flat = og_worldgen::Field::from_fn(region, |_, _| 0.0f32);
    // North of z = 0, over 400 m a side.
    let weights = |azimuth: f32| {
        let mask = Mask {
            areas: vec![Area {
                shape: Shape::Polygon {
                    points: vec![
                        [-900.0, -900.0],
                        [900.0, -900.0],
                        [900.0, 0.0],
                        [-900.0, 0.0],
                    ],
                },
                falloff: 0.0,
            }],
            breakup: Some(Breakup {
                reach: 100.0,
                wavelength: 12.0,
                octaves: 2,
                stretch: 5.0,
                azimuth,
                seed: 3,
            }),
            ..Mask::default()
        };
        let w = mask.over(&Lattice { spacing: [1.0; 2] }, [200.0, 200.0], &flat);
        move |x: usize, z: usize| w.at(x, z) > 0.5
    };
    // Outlines crossed along x and along z in the strip about the edge.
    let crossings = |on: &dyn Fn(usize, usize) -> bool| {
        let strip = || (170..230).flat_map(|z| (0..n - 1).map(move |x| (x, z)));
        [
            strip().filter(|&(x, z)| on(x, z) != on(x + 1, z)).count(),
            strip().filter(|&(x, z)| on(x, z) != on(x, z + 1)).count(),
        ]
    };
    let east = weights(90.0);
    assert!(
        (0..n).all(|x| (0..95).all(|z| east(x, z))),
        "bare past its reach"
    );
    assert!(
        (0..n).all(|x| (305..n).all(|z| !east(x, z))),
        "covered past its reach"
    );
    assert!((0..n).any(|x| !east(x, 185)) && (0..n).any(|x| east(x, 215)));
    let [x, z] = crossings(&east);
    assert!(z > 2 * x, "along x: {x} crossings, across: {z}");
    let [x, z] = crossings(&weights(0.0));
    assert!(x > 2 * z, "along z: {z} crossings, across: {x}");
}

/// Nothing stands alone on a crest: whatever rises above its line is far
/// wider than it is high. And the hill behind climbs no steeper along the
/// crest than away from it, though blocks have fallen here and not there.
#[test]
fn a_crest_carries_no_pillar_and_its_hill_no_step() {
    use og_core::glam::Vec3;
    use og_worldgen::cliffs::{Cliffs, cliffs};
    let region = Region {
        start: [0, 0],
        size: [65, 121],
        halo: 0,
    };
    let (mut slimmest, mut steepest) = (f32::MAX, 0.0f32);
    for seed in 0..12 {
        let mut field = og_worldgen::Field::from_fn(region, |c, _| {
            20.0 - 9.0 * ((c as f32 * 0.5 - 14.0) / 3.0).clamp(0.0, 1.0)
        });
        let built = cliffs(
            &Lattice { spacing: [0.5; 2] },
            &mut field,
            &vec![false; region.len()],
            Default::default(),
            &Cliffs {
                strata: Default::default(),
                slope: 50.0,
                height: 4.0,
                step: 0.5,
                relief: 0.8,
                bed: 1.1,
                hard: 0.5,
                joint: 1.6,
                batter: 8.0,
                ledges: None,
                talus: 0.0,
                layer: None,
                apron: None,
                rock: Default::default(),
                seed,
            },
        )
        .unwrap();
        // The wall's outline against the sky, every 0.1 m along it.
        let mut sky = vec![f32::MIN; 601];
        for face in &built.faces {
            for t in face.indices.as_chunks::<3>().0 {
                let q = t.map(|v| Vec3::from(face.positions[v as usize]));
                for (a, b) in [(q[0], q[1]), (q[1], q[2]), (q[2], q[0])] {
                    let cuts = (a.distance(b) / 0.05).ceil().max(1.0);
                    for k in 0..=cuts as usize {
                        let on = a.lerp(b, k as f32 / cuts);
                        let top = &mut sky[(on.z * 10.0).round().clamp(0.0, 600.0) as usize];
                        *top = top.max(on.y);
                    }
                }
            }
        }
        for at in 60..=540 {
            for down in [0.6, 0.9, 1.2] {
                let low = |k: &usize| sky[*k] < sky[at] - down;
                let from = (0..at).rev().find(low);
                let to = (at..sky.len()).find(low);
                if let (Some(from), Some(to)) = (from, to) {
                    slimmest = slimmest.min((to - from) as f32 * 0.1 / down);
                }
            }
        }
        for r in 12..108 {
            for c in 20..27 {
                let [a, b] = [r, r + 1].map(|r| field.data[r * 65 + c]);
                steepest = steepest.max((a - b).abs() / 0.5);
            }
        }
    }
    assert!(slimmest > 2.5, "{slimmest} times as wide as it is high");
    assert!(steepest < 1.2, "the hill climbs {steepest} along its crest");
}

/// A cliff that dies out comes down to its slope at either end over some way,
/// whatever its rock: it does not stop at full height as a tower does.
#[test]
fn a_cliff_steps_down_to_its_ends() {
    use og_core::glam::Vec3;
    use og_worldgen::cliffs::{Cliffs, cliffs};
    let region = Region {
        start: [0, 0],
        size: [81, 161],
        halo: 0,
    };
    // The share of the scarp's height the face has 3 m and 9 m from an end.
    let ends = |bed: f32, joint: f32, cut: bool| {
        // Its share of the scarp's ten metres so far from an end.
        let mut stands = [0.0f32; 2];
        for seed in 0..6 {
            // Ten metres of scarp, which eases to 1 in 2 past either end.
            let mut field = og_worldgen::Field::from_fn(region, |c, r| {
                let (x, z) = (c as f32 * 0.5 - 14.0, r as f32 * 0.5);
                let gentle = (((z - 40.0).abs() - 24.0) / 3.0).clamp(0.0, 1.0);
                let gentle = if cut { 0.0 } else { gentle };
                20.0 - 10.0 * (x / (3.0 + 17.0 * gentle)).clamp(0.0, 1.0)
            });
            let built = cliffs(
                &Lattice { spacing: [0.5; 2] },
                &mut field,
                &vec![false; region.len()],
                Default::default(),
                &Cliffs {
                    strata: Default::default(),
                    slope: 50.0,
                    height: 4.0,
                    step: 0.5,
                    relief: 0.8,
                    bed,
                    hard: 0.5,
                    joint,
                    batter: 8.0,
                    ledges: None,
                    talus: 0.0,
                    layer: None,
                    apron: None,
                    rock: Default::default(),
                    seed,
                },
            )
            .unwrap();
            let rock: Vec<_> = built.faces.iter().filter(|f| !f.ground).collect();
            assert_eq!(rock.len(), 1);
            let m = rock[0];
            assert_eq!(pinholes(m), 0);
            // How high the face, not what covers it, stands every 0.1 m.
            let mut sky = vec![f32::MIN; 801];
            let ground = |q: Vec3| {
                let lattice = Lattice { spacing: [0.5; 2] };
                og_worldgen::ground::value(&lattice, &field, q.x.into(), q.z.into())
                    .map_or(f32::MIN, |g| g.height)
            };
            for t in m.indices.as_chunks::<3>().0 {
                let q = t.map(|v| Vec3::from(m.positions[v as usize]));
                let n = (q[1] - q[0]).cross(q[2] - q[0]).normalize_or_zero();
                if n.x < 0.6 {
                    continue;
                }
                for (a, b) in [(q[0], q[1]), (q[1], q[2]), (q[2], q[0])] {
                    let cuts = (a.distance(b) / 0.05).ceil().max(1.0);
                    for k in 0..=cuts as usize {
                        let on = a.lerp(b, k as f32 / cuts);
                        if on.y > ground(on) {
                            let at = &mut sky[(on.z * 10.0).round().clamp(0.0, 800.0) as usize];
                            *at = at.max(on.y);
                        }
                    }
                }
            }
            let from = sky.iter().position(|&y| y > f32::MIN).unwrap();
            let to = sky.iter().rposition(|&y| y > f32::MIN).unwrap();
            for (stands, off) in stands.iter_mut().zip([30, 90]) {
                *stands += (sky[from + off] + sky[to - off] - 20.0) / 120.0;
            }
        }
        stands
    };
    // Cut off on steep ground, by the edge of the terrain here, it comes down
    // over its height; where the ground eases it stands for longer.
    for (bed, joint) in [(1.1, 1.6), (0.95, 4.5), (3.2, 4.5)] {
        let [cut, eased] = [true, false].map(|cut| ends(bed, joint, cut));
        assert!(cut[0] < 0.7, "bed {bed}: {cut:?} of its height, cut off");
        assert!(eased[0] < 0.8, "bed {bed}: {eased:?} of its height");
        assert!(eased[0] > cut[0] + 0.2, "bed {bed}: {cut:?}, {eased:?}");
        assert!(
            cut[1] > 0.5 && eased[1] > 0.6,
            "bed {bed}: {cut:?}, {eased:?}"
        );
    }
}

/// A strip a few metres wide up a mountainside, steep from foot to top, is an
/// outcrop on it: not a wall as high as the mountain, standing where the strip's
/// middle height runs with nothing behind it.
#[test]
fn a_narrow_scarp_stands_no_higher_than_it_is_wide() {
    use og_worldgen::cliffs::{Cliffs, Share, cliffs};
    let region = Region {
        start: [0, 0],
        size: [81, 161],
        halo: 0,
    };
    let hill = |z: f32| 1.35 * z.clamp(10.0, 70.0);
    let mut field = og_worldgen::Field::from_fn(region, |_, r| hill(0.5 * r as f32));
    let wide = 8.0f32;
    let mask: Vec<f32> = (0..region.len())
        .map(|i| ((0.5 * (i % 81) as f32 - 20.0).abs() <= 0.5 * wide) as u8 as f32)
        .collect();
    let lattice = Lattice { spacing: [0.5; 2] };
    let p = Cliffs {
        slope: 50.0,
        height: 5.0,
        step: 1.0,
        relief: 0.5,
        bed: 1.5,
        joint: 3.0,
        batter: 10.0,
        ..fall_rock(3)
    };
    let share = Share {
        mask: Some(&mask),
        ..Default::default()
    };
    let owned = vec![false; region.len()];
    let built = cliffs(&lattice, &mut field, &owned, share, &p).unwrap();
    assert!(!built.faces.is_empty());
    let rock = built.faces.iter().filter(|m| !m.ground);
    let over = (rock.flat_map(|m| &m.positions))
        .map(|q| q[1] - hill(q[2]))
        .fold(f32::MIN, f32::max);
    assert!(over < wide, "it stands {over} m out of the hill");
}

/// Where a mask cuts a scarp off, the slope past it stays as it was, and so does
/// the hill over the rock as that runs out: neither is dug into a pit.
#[test]
fn a_scarp_cut_off_by_a_mask_digs_no_pit() {
    use og_worldgen::cliffs::{Cliffs, Share, cliffs};
    let region = Region {
        start: [0, 0],
        size: [81, 161],
        halo: 0,
    };
    // 30 m at 56 degrees, all along; the stage has the middle of it.
    let before =
        og_worldgen::Field::from_fn(region, |c, _| (1.5 * (c as f32 - 30.0)).clamp(0.0, 30.0));
    let (w, within) = (region.columns(), 40..121);
    let mask: Vec<f32> = (0..region.len())
        .map(|i| f32::from(u8::from(within.contains(&(i / w)))))
        .collect();
    for seed in 0..4 {
        let mut after = before.clone();
        let built = cliffs(
            &Lattice { spacing: [1.0; 2] },
            &mut after,
            &vec![false; region.len()],
            Share {
                mask: Some(&mask),
                ..Default::default()
            },
            &Cliffs {
                strata: Default::default(),
                slope: 45.0,
                height: 9.0,
                step: 4.0,
                relief: 0.8,
                bed: 2.0,
                hard: 0.5,
                joint: 5.0,
                batter: 12.0,
                ledges: None,
                talus: 0.25,
                layer: None,
                apron: None,
                rock: Default::default(),
                seed,
            },
        )
        .unwrap();
        assert!(!built.faces.is_empty());
        let mut worst = [0.0f32; 2];
        for r in 0..region.rows() {
            // The hill over the scarp near an end, and all the ground past it
            // but the cell its foot lies in.
            let past = r < within.start - 1 || r > within.end;
            if !past && (r < within.start || (46..115).contains(&r) || r >= within.end) {
                continue;
            }
            for c in (if past { 0 } else { 48 })..w {
                let down = before.data[r * w + c] - after.data[r * w + c];
                worst[usize::from(past)] = worst[usize::from(past)].max(down);
            }
        }
        assert!(
            worst[0] < 1.0,
            "the hill lies {} m lower, seed {seed}",
            worst[0]
        );
        assert!(
            worst[1] < 1.0,
            "past the mask {} m lower, seed {seed}",
            worst[1]
        );
    }
}

/// Where a river comes down a scarp, the cliff stands at its full height to
/// either side of the water, and the hill behind it stays: brought down there,
/// it would leave the river alone on a pillar.
#[test]
fn a_cliff_stands_whole_beside_a_waterfall() {
    use og_worldgen::cliffs::{Cliffs, Share, cliffs};
    let region = Region {
        start: [0, 0],
        size: [81, 161],
        halo: 0,
    };
    // 30 m at 56 degrees, all along; a river 11 m wide comes down its middle.
    let before =
        og_worldgen::Field::from_fn(region, |c, _| (1.5 * (c as f32 - 30.0)).clamp(0.0, 30.0));
    let (w, river) = (region.columns(), 75..86);
    let owned: Vec<bool> = (0..region.len())
        .map(|i| river.contains(&(i / w)))
        .collect();
    for seed in 0..4 {
        let mut after = before.clone();
        let built = cliffs(
            &Lattice { spacing: [1.0; 2] },
            &mut after,
            &owned,
            Share::default(),
            &Cliffs {
                strata: Default::default(),
                slope: 45.0,
                height: 9.0,
                step: 1.0,
                relief: 0.8,
                bed: 2.0,
                hard: 0.5,
                joint: 5.0,
                batter: 12.0,
                ledges: None,
                talus: 0.25,
                layer: None,
                apron: None,
                rock: Default::default(),
                seed,
            },
        )
        .unwrap();
        // The rock beside the water, on either bank.
        for bank in [70.0..75.0f32, 86.0..91.0] {
            let top = (built.faces.iter().filter(|m| !m.ground))
                .flat_map(|m| &m.positions)
                .filter(|q| bank.contains(&q[2]))
                .map(|q| q[1])
                .fold(f32::MIN, f32::max);
            assert!(top > 26.0, "rock {top} m high at {bank:?}, seed {seed}");
        }
        for r in 45..116 {
            let down = |c: usize| before.data[r * w + c] - after.data[r * w + c];
            if river.contains(&r) {
                assert!((0..w).all(|c| down(c) == 0.0), "the river's ground at {r}");
            }
            let most = (56..w).map(down).fold(0.0, f32::max);
            assert!(
                most < 1.0,
                "the hill lies {most} m lower at {r}, seed {seed}"
            );
        }
    }
}

/// A scarp is built whatever length its mask leaves it: where its last station
/// rounds to past its end, that has no rock, not less than none.
#[test]
fn a_scarp_cut_off_at_any_length_is_built() {
    use og_worldgen::cliffs::{Cliffs, Share, cliffs};
    let region = Region {
        start: [0, 0],
        size: [41, 65],
        halo: 0,
    };
    let w = region.columns();
    // The stage has the middle of a scarp 15 m high.
    let mask: Vec<f32> = (0..region.len())
        .map(|i| f32::from(u8::from((8..50).contains(&(i / w)))))
        .collect();
    for k in 0..60 {
        let mut field =
            og_worldgen::Field::from_fn(region, |c, _| (1.5 * (c as f32 - 16.0)).clamp(0.0, 15.0));
        let spacing = 1.0 + 0.0007 * f64::from(k);
        let built = cliffs(
            &Lattice {
                spacing: [spacing; 2],
            },
            &mut field,
            &vec![false; region.len()],
            Share {
                mask: Some(&mask),
                ..Default::default()
            },
            &Cliffs {
                strata: Default::default(),
                slope: 45.0,
                height: 6.0,
                step: 3.6,
                relief: 0.8,
                bed: 3.0,
                hard: 0.5,
                joint: 6.0,
                batter: 12.0,
                ledges: None,
                talus: 0.25,
                layer: None,
                apron: None,
                rock: Default::default(),
                seed: 0,
            },
        )
        .unwrap();
        assert!(!built.faces.is_empty(), "no face at {spacing} m");
    }
}

/// Round the bends of a tall face and to its ends the hill comes down with the
/// rock: hardly any of it stands clear of the ground behind, as a wall would.
#[test]
fn a_tall_winding_face_keeps_its_hill_behind_it() {
    use og_core::glam::{Vec3, Vec3Swizzles};
    use og_worldgen::cliffs::{Cliffs, cliffs};
    let region = Region {
        start: [0, 0],
        size: [121, 161],
        halo: 0,
    };
    // Forty metres of winding scarp, which eases past either end.
    let bare = |c: i32, r: i32| {
        let gentle = (((r as f32 - 80.0).abs() - 45.0) / 10.0).clamp(0.0, 1.0);
        let brow = 50.0 + 12.0 * og_core::math::sin_cos(r as f32 * 0.12).0;
        100.0 - 40.0 * ((c as f32 - brow) / (12.0 + 50.0 * gentle)).clamp(0.0, 1.0)
    };
    let mut clear = Vec::new();
    for seed in 0..6 {
        let mut field = og_worldgen::Field::from_fn(region, |c, r| bare(c as i32, r as i32));
        let built = cliffs(
            &Lattice { spacing: [1.0; 2] },
            &mut field,
            &vec![false; region.len()],
            Default::default(),
            &Cliffs {
                strata: Default::default(),
                slope: 50.0,
                height: 8.0,
                step: 1.0,
                relief: 1.0,
                bed: 2.0,
                hard: 0.5,
                joint: 4.0,
                batter: 8.0,
                ledges: None,
                talus: 0.0,
                layer: None,
                apron: None,
                rock: Default::default(),
                seed,
            },
        )
        .unwrap();
        // The highest rock over each sample.
        let mut top = vec![f32::MIN; region.len()];
        for face in &built.faces {
            for t in face.indices.as_chunks::<3>().0 {
                let q = t.map(|v| Vec3::from(face.positions[v as usize]));
                let long = q[0]
                    .distance(q[1])
                    .max(q[1].distance(q[2]))
                    .max(q[2].distance(q[0]));
                let cuts = (long / 0.4).ceil().max(1.0) as usize;
                for (u, v) in (0..=cuts).flat_map(|u| (0..=cuts - u).map(move |v| (u, v))) {
                    let on = Vec3::new(u as f32, v as f32, (cuts - u - v) as f32) / cuts as f32;
                    let on = q[0] * on.x + q[1] * on.y + q[2] * on.z;
                    let at = on
                        .xz()
                        .round()
                        .clamp([0.0; 2].into(), [120.0, 160.0].into());
                    let top = &mut top[at.y as usize * 121 + at.x as usize];
                    *top = top.max(on.y);
                }
            }
        }
        // Beside the rock, where the hill had stood as high, how far below it
        // the ground lies now.
        for (r, c) in (1..160).flat_map(|r| (1..120).map(move |c| (r, c))) {
            let at = r * 121 + c;
            let rock = |at: usize| top[at] > field.data[at] + 0.3;
            let beside = [
                at - 122,
                at - 121,
                at - 120,
                at - 1,
                at + 1,
                at + 120,
                at + 121,
                at + 122,
            ];
            let near = beside.into_iter().filter(|&at| rock(at));
            let near = near.map(|at| top[at]).fold(f32::MIN, f32::max);
            if !rock(at) && near > f32::MIN && bare(c as i32, r as i32) >= near - 1.0 {
                clear.push(near - field.data[at]);
            }
        }
    }
    let far = clear.iter().filter(|&&down| down > 4.0).count();
    let share = far as f32 / clear.len() as f32;
    assert!(
        share < 0.15,
        "{share} of the hill beside the rock lies 4 m below it"
    );
}

/// A crest a little lower than the ground behind it is level all the same.
#[test]
fn a_crest_below_the_ground_behind_stays_level() {
    use og_core::glam::{Vec2, Vec3, Vec3Swizzles};
    use og_worldgen::cliffs::{Cliffs, cliffs};
    let region = Region {
        start: [0, 0],
        size: [65, 65],
        halo: 0,
    };
    let mut level = 0;
    for seed in 0..112 {
        let mut field = og_worldgen::Field::from_fn(region, |c, _| {
            20.0 - 9.0 * ((c as f32 * 0.5 - 14.0) / 3.0).clamp(0.0, 1.0)
        });
        let built = cliffs(
            &Lattice { spacing: [0.5; 2] },
            &mut field,
            &vec![false; region.len()],
            Default::default(),
            &Cliffs {
                strata: Default::default(),
                slope: 50.0,
                height: 4.0,
                step: 0.5,
                relief: 0.5,
                bed: 0.8,
                hard: 0.5,
                joint: 1.2,
                batter: 8.0,
                ledges: None,
                talus: 0.0,
                layer: None,
                apron: None,
                rock: Default::default(),
                seed,
            },
        )
        .unwrap();
        // The highest thing round each sample, every 0.1 m, and whether rock
        // that stands in the open takes its material from there (a cell and a
        // half out along its normal), as the sides of steps in the crest and
        // the undersides of beds do. It asks every 0.05 m, so as much further out.
        let lattice = Lattice { spacing: [0.5; 2] };
        let ground = |q: Vec2| {
            let at = og_worldgen::ground::value(&lattice, &field, q.x.into(), q.y.into());
            at.map_or(f32::MIN, |g| g.height)
        };
        let at = |c: usize, r: usize| Vec2::new(c as f32, r as f32) * 0.5;
        let near = |q: Vec2, c: usize, r: usize| (q - at(c, r)).abs().max_element() < 0.55;
        // Towards its ends the wall is lower, and so is the step behind.
        let cells = || (18..=46).flat_map(|r| (26..=28).map(move |c| (c, r)));
        let round = |q: Vec2| {
            let [c, r] = (q * 2.0).max(Vec2::ZERO).to_array().map(|v| v as usize);
            (r..=r + 1).flat_map(move |r| (c..=c + 1).map(move |c| (c, r)))
        };
        let mut read = std::collections::BTreeSet::new();
        // By tenths of a metre.
        let mut tops = vec![[f32::MIN; 330]; 330];
        for face in &built.faces {
            for t in face.indices.as_chunks::<3>().0 {
                let q = t.map(|v| Vec3::from(face.positions[v as usize]));
                let n = t.map(|v| Vec3::from(face.normals[v as usize]));
                if q.iter().all(|q| !(12.0..16.0).contains(&q.x)) {
                    continue;
                }
                let up = (q[1] - q[0]).cross(q[2] - q[0]).normalize_or_zero().y;
                // Where the shading turns, what is read lies further apart.
                let long = (0..3).map(|k| [k, (k + 1) % 3]);
                let long = long.map(|[a, b]| q[a].distance(q[b]) + 0.75 * n[a].distance(n[b]));
                let cuts = (long.fold(0.0, f32::max) / 0.05).ceil().max(1.0) as usize;
                for (u, v) in (0..=cuts).flat_map(|u| (0..=cuts - u).map(move |v| (u, v))) {
                    let on = Vec3::new(u as f32, v as f32, (cuts - u - v) as f32) / cuts as f32;
                    let mix = |of: [Vec3; 3]| of[0] * on.x + of[1] * on.y + of[2] * on.z;
                    let (p, out) = (mix(q), mix(n).normalize_or_zero());
                    let stands = up < 0.8 && p.y > ground(p.xz());
                    for q in [p.xz(), p.xz() + out.xz() * 0.75] {
                        read.extend(round(q).filter(|&(c, r)| stands && near(q, c, r)));
                    }
                    let place = (p.xz() * 10.0).round().max(Vec2::ZERO).as_uvec2();
                    let top = &mut tops[place.x as usize][place.y as usize];
                    *top = top.max(p.y);
                }
            }
        }
        // How far what is seen from above rises and falls within `reach`.
        let step = |c: usize, r: usize, reach: i32| {
            let heights = (-reach..=reach).flat_map(|x| (-reach..=reach).map(move |z| [x, z]));
            let [low, high] = heights
                .map(|[x, z]| {
                    let place = [5 * c as i32 + x, 5 * r as i32 + z];
                    let q = Vec2::new(place[0] as f32, place[1] as f32) * 0.1;
                    ground(q).max(tops[place[0] as usize][place[1] as usize])
                })
                .fold([f32::MAX, f32::MIN], |[low, high], y| {
                    [low.min(y), high.max(y)]
                });
            high - low
        };
        for (c, r) in cells() {
            if step(c, r, 2) > 0.2 {
                continue;
            }
            let slope = built.walls[r * region.columns() + c];
            let place = format!("column {c}, row {r}, seed {seed}");
            // The ground behind the crest steps by 9 m under it. A tenth of
            // that may stand out of the rock before it counts as a scarp.
            if step(c, r, 5) < 0.9 {
                assert!(slope >= 0.0, "a level top reads the step: {place}");
            }
            if !read.contains(&(c, r)) {
                assert_eq!(slope, 0.0, "{place}");
                level += 1;
            }
        }
    }
    assert!(level > 100, "too few level tops: {level}");
}

/// Perlin fbm at a 1.8 km wavelength in metres, on a lattice whose
/// spacing is not a power of two, far from the origin.
fn setup() -> (Lattice, Noise, Region) {
    let lattice = Lattice {
        spacing: [0.7, 1.3],
    };
    let noise = Noise {
        fbm: Fbm {
            seed: 11,
            kind: NoiseKind::Perlin,
            octaves: 6,
            frequency: 1.0 / 1800.0,
            lacunarity: 2.0,
            gain: 0.5,
            ..Fbm::default()
        },
        amplitude: 450.0,
        offset: 120.0,
    };
    let tile = Region {
        start: [3_000_000, -1_750_000],
        size: [257, 257],
        halo: 0,
    };
    (lattice, noise, tile)
}

#[test]
fn adjacent_tiles_share_their_edges_and_a_halo_reaches_the_neighbour() {
    let (lattice, noise, a) = setup();
    let fa = sample::noise(&lattice, a, &noise);
    let east = sample::noise(&lattice, a.neighbour([1, 0]), &noise);
    let south = sample::noise(&lattice, a.neighbour([0, 1]), &noise);
    let last = 256;
    let mut moved = 0.0f32;
    for k in 0..257 {
        assert_eq!(
            fa.at(last, k).to_bits(),
            east.at(0, k).to_bits(),
            "east edge, row {k}"
        );
        assert_eq!(
            fa.at(k, last).to_bits(),
            south.at(k, 0).to_bits(),
            "south edge, column {k}"
        );
        moved = moved.max((fa.at(last, k) - fa.at(last - 1, k)).abs());
    }
    // The edge is real terrain, not a constant: neighbouring samples differ.
    assert!(moved > 0.0);

    // A halo of 8 computes the same interior and the neighbour's first
    // columns past the shared edge.
    let haloed = sample::noise(&lattice, a.with_halo(8), &noise);
    assert_eq!(haloed.interior(), fa);
    for k in 0..257 {
        for d in 0..=8 {
            assert_eq!(
                haloed.at(8 + last + d, 8 + k).to_bits(),
                east.at(d, k).to_bits()
            );
        }
    }
}

mod graph {
    //! The stage graph's contract: editing a late stage re-runs only that
    //! stage, and a local stage's reach is covered by halo, so a tile
    //! computes the samples a larger region computes.
    use super::setup;
    use og_core::hash::StableHasher;
    use og_worldgen::graph::{Context, Graph, Layer, MemoryStore, Reach, Stage};
    use og_worldgen::sample::{self, Noise};
    use og_worldgen::{Field, Region};

    pub(super) struct Source(pub(super) Noise);
    impl Stage for Source {
        fn kind(&self) -> &'static str {
            "noise"
        }
        fn reads(&self) -> &'static [&'static str] {
            &[]
        }
        fn writes(&self) -> &'static [&'static str] {
            &["height"]
        }
        fn params(&self, h: &mut StableHasher) {
            h.write_u32(self.0.fbm.seed);
            h.write_u32(self.0.amplitude.to_bits());
        }
        fn run(&self, cx: &Context, _: &[&Layer]) -> Result<Vec<Layer>, String> {
            Ok(vec![Layer::F32(sample::noise(
                cx.lattice, cx.region, &self.0,
            ))])
        }
    }

    /// A 3 × 3 box blur: reach 1.
    struct Blur;
    impl Stage for Blur {
        fn kind(&self) -> &'static str {
            "blur"
        }
        fn reads(&self) -> &'static [&'static str] {
            &["height"]
        }
        fn writes(&self) -> &'static [&'static str] {
            &["height"]
        }
        fn reach(&self) -> Reach {
            Reach::Local(1)
        }
        fn params(&self, _: &mut StableHasher) {}
        fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
            let f = i[0].f32()?;
            Ok(vec![Layer::F32(Field::from_fn(cx.region, |c, r| {
                let mut s = 0.0;
                for dr in 0..3 {
                    for dc in 0..3 {
                        s += f.at(c + dc, r + dr);
                    }
                }
                s / 9.0
            }))])
        }
    }

    struct Offset(f32);
    impl Stage for Offset {
        fn kind(&self) -> &'static str {
            "offset"
        }
        fn reads(&self) -> &'static [&'static str] {
            &["height"]
        }
        fn writes(&self) -> &'static [&'static str] {
            &["height"]
        }
        fn params(&self, h: &mut StableHasher) {
            h.write_u32(self.0.to_bits());
        }
        fn run(&self, cx: &Context, i: &[&Layer]) -> Result<Vec<Layer>, String> {
            let f = i[0].f32()?;
            Ok(vec![Layer::F32(Field::from_fn(cx.region, |c, r| {
                f.at(c, r) + self.0
            }))])
        }
    }

    fn recipe(offset: f32) -> (Graph, og_worldgen::graph::Port) {
        let (_, noise, _) = setup();
        let mut g = Graph::new();
        let a = g.add(Source(noise), &[]).unwrap();
        let b = g.add(Blur, &[g.port(a, "height").unwrap()]).unwrap();
        let c = g
            .add(Offset(offset), &[g.port(b, "height").unwrap()])
            .unwrap();
        let out = g.port(c, "height").unwrap();
        (g, out)
    }

    #[test]
    fn a_late_edit_reruns_only_that_stage() {
        let (lattice, _, tile) = setup();
        let mut store = MemoryStore::default();
        let (g, out) = recipe(2.0);
        let first = g.eval(&lattice, tile, 7, &[out], &mut store).unwrap();
        assert_eq!(first.ran, [0, 1, 2]);
        assert!(
            g.eval(&lattice, tile, 7, &[out], &mut store)
                .unwrap()
                .ran
                .is_empty()
        );
        let (g, out) = recipe(5.0);
        let edited = g.eval(&lattice, tile, 7, &[out], &mut store).unwrap();
        assert_eq!(edited.ran, [2]);
        let (a, b) = (
            first.layers[0].f32().unwrap(),
            edited.layers[0].f32().unwrap(),
        );
        assert_eq!(a.at(10, 10) + 3.0, b.at(10, 10));
    }

    #[test]
    fn halo_covers_a_local_stage_reach() {
        let (lattice, _, tile) = setup();
        let (g, out) = recipe(0.0);
        let east = tile.neighbour([1, 0]);
        let big = Region {
            start: tile.start,
            size: [513, 257],
            halo: 0,
        };
        let mut store = MemoryStore::default();
        let a = g
            .eval(&lattice, tile, 7, &[out], &mut store)
            .unwrap()
            .layers
            .remove(0);
        let b = g
            .eval(&lattice, east, 7, &[out], &mut store)
            .unwrap()
            .layers
            .remove(0);
        let whole = g
            .eval(&lattice, big, 7, &[out], &mut store)
            .unwrap()
            .layers
            .remove(0);
        let (a, b, whole) = (a.f32().unwrap(), b.f32().unwrap(), whole.f32().unwrap());
        for r in 0..257 {
            for c in 0..257 {
                assert_eq!(a.at(c, r).to_bits(), whole.at(c, r).to_bits());
                assert_eq!(b.at(c, r).to_bits(), whole.at(256 + c, r).to_bits());
            }
        }
    }

    /// Reproduction 1 after erosion: noise, fluvial and thermal erosion
    /// through the graph on two adjacent tiles share their edges bit for
    /// bit (the stages' reach is the halo they need), and the erosion's
    /// blocks give the same bits with lanes on and off.
    #[test]
    fn eroded_tiles_share_their_edges_with_lanes_on_and_off() {
        use og_worldgen::simulate::{Fluvial, FluvialBlocks, Thermal};
        use og_worldgen::strata::Strata;
        let (lattice, noise, _) = setup();
        let mut g = Graph::new();
        let a = g.add(Source(noise), &[]).unwrap();
        // The macro drainage under the tiles: any local field will do.
        let area = Noise {
            fbm: og_core::noise::Fbm {
                seed: 29,
                ..noise.fbm
            },
            amplitude: 600.0,
            offset: 900.0,
        };
        let m = g.add(Source(area), &[]).unwrap();
        let fluvial = FluvialBlocks {
            fluvial: Fluvial {
                steps: 20,
                erosion: 2e-2,
                ..Fluvial::default()
            },
            cell: 40.0,
        };
        // Part of it cuts, and the ground is held in places.
        let mut part = |amplitude: f32, offset: f32| {
            let fbm = area.fbm;
            let noise = Noise {
                fbm,
                amplitude,
                offset,
            };
            g.add(Source(noise), &[]).unwrap()
        };
        let (cutting, held) = (part(300.0, 600.0), part(1.0, 0.2));
        let inputs = [a, m, cutting, held].map(|n| g.port(n, "height").unwrap());
        let b = g.add(fluvial, &inputs).unwrap();
        // Bedrock tilted across the tiles: each sample's rock is read
        // from its own place, so the edges still agree.
        let thermal = Thermal {
            iterations: 6,
            strata: Strata {
                thickness: 8.0,
                hard: 0.4,
                dip: 12.0,
                azimuth: 30.0,
                cliff: 80.0,
                fold: 5.0,
                fold_length: 90.0,
                faults: 40.0,
                throw: 3.0,
                ..Strata::default()
            },
            ..Thermal::default()
        };
        let c = g.add(thermal, &[g.port(b, "height").unwrap()]).unwrap();
        let (before, after) = (g.port(a, "height").unwrap(), g.port(c, "height").unwrap());
        let tile = Region {
            start: [3_000_000, -1_750_000],
            size: [129, 129],
            halo: 0,
        };
        let eval = |region: Region| {
            let mut store = MemoryStore::default();
            let mut out = g
                .eval(&lattice, region, 7, &[before, after], &mut store)
                .unwrap()
                .layers;
            let after = out.pop().unwrap().f32().unwrap().clone();
            (out.pop().unwrap().f32().unwrap().clone(), after)
        };
        let (input, fa) = eval(tile);
        let (_, east) = eval(tile.neighbour([1, 0]));
        let (_, south) = eval(tile.neighbour([0, 1]));
        let mut moved = 0.0f32;
        for k in 0..129 {
            assert_eq!(
                fa.at(128, k).to_bits(),
                east.at(0, k).to_bits(),
                "east edge, row {k}"
            );
            assert_eq!(
                fa.at(k, 128).to_bits(),
                south.at(k, 0).to_bits(),
                "south edge, column {k}"
            );
            for c in 0..129 {
                moved = moved.max((fa.at(c, k) - input.at(c, k)).abs());
            }
        }
        // Erosion did something to the tile.
        assert!(moved > 1.0, "largest change {moved} m");
        let (_, serial) = og_lanes::with_enabled(false, || eval(tile));
        assert_eq!(serial, fa);
    }
}

/// Reproduction 8: erosion's books. Fluvial erosion never digs below the
/// outlet a sample drains to, so the field's minimum is its floor; per
/// sample the height moves by the sediment it gained less what it wore;
/// thermal erosion only moves material between samples.
#[test]
fn erosion_keeps_its_floor_and_its_volume() {
    use og_worldgen::simulate::{self, Fluvial, Thermal};
    let (lattice, noise, _) = setup();
    let region = Region {
        start: [0, 0],
        size: [257, 257],
        halo: 0,
    };
    let input = sample::noise(&lattice, region, &noise);
    let (eroded, flow) = simulate::fluvial(
        &input,
        &lattice,
        &Fluvial {
            erosion: 2e-3,
            ..Fluvial::default()
        },
    );
    let floor = input.data.iter().copied().fold(f32::MAX, f32::min);
    for i in 0..region.len() {
        let h = eroded.height.data[i];
        assert!(h >= floor, "sample {i}: {h} below the floor {floor}");
        let books = input.data[i] + eroded.sediment.data[i] - eroded.wear.data[i];
        assert!((h - books).abs() <= 1e-3, "sample {i}: {h} against {books}");
        assert!(flow.data[i] >= (0.7 * 1.3) * 0.999);
    }
    let sum = |f: &[f32]| f.iter().map(|&x| f64::from(x)).sum::<f64>();
    let worn = sum(&eroded.wear.data);
    assert!(worn > 0.0 && sum(&eroded.sediment.data) > 0.0);

    let slumped = simulate::thermal(&eroded.height, &lattice, &Thermal::default());
    let (before, after) = (sum(&eroded.height.data), sum(&slumped.height.data));
    assert!(sum(&slumped.wear.data) > 0.0);
    assert!(
        (after - before).abs()
            <= 1e-6 * sum(&input.data.iter().map(|x| x.abs()).collect::<Vec<_>>()),
        "thermal moved the volume by {} m·samples",
        after - before
    );
}

/// The classify stages over tiles with a halo: two neighbours agree bit for
/// bit on their shared edge (slope and exposure read neighbours, so each
/// tile computes a halo that covers them), and two biomes meeting over an
/// altitude fade cross over with no step between samples.
#[test]
fn biomes_blend_without_steps_and_agree_across_tiles() {
    use og_worldgen::analyse;
    use og_worldgen::classify::{self, Band, Paint, Rule};
    use og_worldgen::graph::{Graph, Layer, MemoryStore};
    let (lattice, noise, a) = setup();
    let a = Region {
        size: [65, 65],
        ..a
    };
    let expo = analyse::Exposure {
        toward: [1.0, 0.5, 0.25],
    };
    let halo = 1;
    // Biome 0 below the tile's middle height, biome 1 above, crossing over
    // a quarter of its range; biome 1 splits into material 1 on shaded faces
    // and material 2 on exposed faces.
    let ground = sample::noise(&lattice, a, &noise);
    let (lo, hi) = ground
        .data
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
    let (mid, fade) = ((lo + hi) * 0.5, (hi - lo) * 0.25);
    let table = [
        Rule {
            weight: 1.0,
            bands: vec![Band {
                input: 0,
                range: [-1e6, mid],
                fade,
            }],
        },
        Rule {
            weight: 1.0,
            bands: vec![Band {
                input: 0,
                range: [mid, 1e6],
                fade,
            }],
        },
    ];
    let mut expos = analyse::exposure(
        &lattice,
        &sample::noise(&lattice, a.with_halo(halo), &noise),
        expo.toward,
    )
    .interior()
    .data;
    expos.sort_by(f32::total_cmp);
    let (expo_mid, spread) = (
        expos[expos.len() / 2],
        (expos[expos.len() * 9 / 10] - expos[expos.len() / 10]) * 0.25,
    );
    let palettes = [
        vec![Paint {
            material: 0,
            rule: Rule {
                weight: 1.0,
                bands: Vec::new(),
            },
        }],
        vec![
            Paint {
                material: 1,
                rule: Rule {
                    weight: 1.0,
                    bands: vec![Band {
                        input: 2,
                        range: [-2.0, expo_mid],
                        fade: spread,
                    }],
                },
            },
            Paint {
                material: 2,
                rule: Rule {
                    weight: 1.0,
                    bands: vec![Band {
                        input: 2,
                        range: [expo_mid, 2.0],
                        fade: spread,
                    }],
                },
            },
        ],
    ];
    // The kernels over a haloed tile, cut to its interior.
    let kernels = |region: Region| {
        let h = sample::noise(&lattice, region.with_halo(halo), &noise);
        let slope = analyse::slope(&lattice, &h);
        let exp = analyse::exposure(&lattice, &h, expo.toward);
        let inputs = [&h, &slope, &exp];
        let biomes = classify::biomes(&inputs, &table).unwrap();
        let (ids, weights) = classify::blend_map(&biomes).unwrap();
        let materials = classify::materials(&ids, &weights, &palettes, &inputs).unwrap();
        let (ids, weights) = classify::blend_map(&materials).unwrap();
        (
            biomes[0].interior(),
            exp.interior(),
            (ids.interior(), weights.interior()),
        )
    };
    // The same recipe as stages: the graph works out each one's halo.
    let mut g = Graph::new();
    let src = g.add(graph::Source(noise), &[]).unwrap();
    let height = g.port(src, "height").unwrap();
    let slope = g.add(analyse::Slope, &[height]).unwrap();
    let exp = g.add(expo, &[height]).unwrap();
    let inputs = [
        height,
        g.port(slope, "slope").unwrap(),
        g.port(exp, "exposure").unwrap(),
    ];
    let biomes = g
        .add(
            classify::Biomes {
                inputs: 3,
                table: table.to_vec(),
            },
            &inputs,
        )
        .unwrap();
    let mut read = vec![
        g.port(biomes, "biome").unwrap(),
        g.port(biomes, "biomeWeight").unwrap(),
    ];
    read.extend(inputs);
    let mats = g
        .add(
            classify::Materials {
                inputs: 3,
                palettes: palettes.to_vec(),
            },
            &read,
        )
        .unwrap();
    let wanted = [
        inputs[2],
        g.port(mats, "material").unwrap(),
        g.port(mats, "materialWeight").unwrap(),
    ];
    let staged = |region: Region| {
        let mut l = g
            .eval(&lattice, region, 7, &wanted, &mut MemoryStore::default())
            .unwrap()
            .layers;
        let (Layer::Rgba8(w), Layer::U32(ids), Layer::F32(exp)) =
            (l.remove(2), l.remove(1), l.remove(0))
        else {
            panic!("exposure, material and materialWeight layers");
        };
        (exp, (ids, w))
    };
    let (b0, kexp, kmap) = kernels(a);
    let (eb0, _, _) = kernels(a.neighbour([1, 0]));
    let (exp, map) = staged(a);
    let (eexp, emap) = staged(a.neighbour([1, 0]));
    assert_eq!(exp, kexp);
    assert_eq!(map, kmap);
    for k in 0..65 {
        assert_eq!(
            b0.at(64, k).to_bits(),
            eb0.at(0, k).to_bits(),
            "biome, row {k}"
        );
        assert_eq!(
            exp.at(64, k).to_bits(),
            eexp.at(0, k).to_bits(),
            "exposure, row {k}"
        );
        assert_eq!(map.0.at(64, k), emap.0.at(0, k), "material ids, row {k}");
        assert_eq!(
            map.1.at(64, k),
            emap.1.at(0, k),
            "material weights, row {k}"
        );
    }
    // The tile spans the crossover: both biomes hold samples outright and
    // the samples between take every share in between, without a step
    // larger than the height's own change over the fade allows.
    let shares = &b0.data;
    assert!(shares.contains(&1.0) && shares.contains(&0.0));
    assert!(shares.iter().filter(|&&w| w > 0.05 && w < 0.95).count() > 100);
    let h = ground;
    for r in 0..65 {
        for c in 1..65 {
            let dw = (b0.at(c, r) - b0.at(c - 1, r)).abs();
            let dh = (h.at(c, r) - h.at(c - 1, r)).abs();
            // smoothstep's steepest slope is 1.5 per fade.
            assert!(
                dw <= 1.5 * dh / fade + 1e-5,
                "step {dw} over {dh} m at {c}, {r}"
            );
        }
    }
    // Every sample is painted, strongest first; the dry and wet halves of
    // biome 1 both appear.
    for w in &map.1.data {
        assert_eq!(w.iter().map(|&w| u32::from(w)).sum::<u32>(), 255);
        assert!(w.windows(2).all(|w| w[0] >= w[1]));
    }
    for m in 0..3u8 {
        assert!(
            map.0.data.iter().any(|ids| ids.to_le_bytes()[0] == m),
            "material {m} leads somewhere"
        );
    }
}

#[test]
fn gullies_leave_low_ground_alone_and_paint_opposite_sides_of_the_ridge_map() {
    use og_worldgen::graph::MemoryStore;
    use og_worldgen::terrain::{
        Band, Breakup, Gullies, Input, MaterialRule, Materials, Moisture, Recipe, Source, Step,
    };
    let heights: Vec<_> = (0..65 * 49)
        .map(|i| (i % 65) as f32 * 0.5 + (i / 65) as f32 * 0.125)
        .collect();
    let mut recipe = Recipe {
        columns: 65,
        rows: 49,
        size: [64.0, 72.0],
        seed: 17,
        sea: None,
        control: None,
        holes: None,
        source: Source::Heights(heights.clone().into()),
        steps: vec![Step::Materials(Materials {
            moisture: Moisture::default(),
            convexity: 16.0,
            exposure: [0.0, 1.0, 0.0],
            breakup: Breakup {
                wavelength: 24.0,
                octaves: 3,
            },
            rules: [Input::Ridge, Input::Drainage]
                .into_iter()
                .enumerate()
                .map(|(i, input)| MaterialRule {
                    layer: i as u32 + 1,
                    weight: 1.0,
                    bands: vec![Band {
                        input,
                        range: [0.5, 1.0],
                        fade: 0.0,
                        breakup: 0.0,
                    }],
                })
                .collect(),
        })],
    };
    assert!(recipe.check().unwrap_err().contains("gullies"));
    recipe.steps.insert(
        0,
        Step::Gullies(Gullies {
            wavelength: 20.0,
            strength: 0.1,
            octaves: 3,
            fade: [8.0, 12.0],
        }),
    );
    let map = recipe
        .run(&mut MemoryStore::default(), &mut |_, _| {})
        .unwrap();
    let control = map.control.unwrap();
    let mut painted = [false; 2];
    for ((&before, &after), pixel) in heights
        .iter()
        .zip(&map.heights)
        .zip(control.as_chunks::<4>().0)
    {
        if before <= 8.0 {
            assert_eq!(before, after);
            assert_eq!(&pixel[1..3], &[0, 0]);
        }
        assert!(after.is_finite());
        assert!(pixel[1] == 0 || pixel[2] == 0);
        painted[0] |= pixel[1] > 0 && after > before;
        painted[1] |= pixel[2] > 0 && after < before;
    }
    assert_eq!(painted, [true, true]);
}

/// The terrain generator's recipe as a graph: editing the materials'
/// rules re-runs only the control map's nodes, and gives what a run
/// from nothing gives.
#[test]
fn a_material_edit_reruns_only_the_materials() {
    use og_worldgen::graph::MemoryStore;
    use og_worldgen::simulate::{Fluvial, Thermal};
    use og_worldgen::terrain::{
        Band, Breakup, Input, Mask, MaterialRule, Materials, Moisture, NoiseSource, Recipe, Source,
        Step, Water,
    };
    let recipe = |slope: f32| Recipe {
        columns: 65,
        rows: 49,
        size: [256.0, 192.0],
        seed: 9,
        sea: Some(4.0),
        control: None,
        holes: None,
        source: Source::Noise(NoiseSource {
            height: [-6.0, 40.0],
            octaves: 5,
            frequency: 3.0,
            lacunarity: 2.0,
            gain: 0.5,
            warp: 0.3,
            mask: Mask::Island(0.4),
        }),
        steps: vec![
            Step::Erosion(Fluvial {
                steps: 20,
                ..Default::default()
            }),
            Step::Thermal(Thermal::default()),
            Step::Shore { width: 2.0 },
            Step::Clamp([-6.0, 40.0]),
            Step::Water(Water {
                source: 40.0 * 16.0,
                ..Default::default()
            }),
            Step::Materials(Materials {
                moisture: Moisture::default(),
                convexity: 16.0,
                exposure: [0.0, 1.0, 0.0],
                breakup: Breakup {
                    wavelength: 32.0,
                    octaves: 3,
                },
                rules: vec![
                    MaterialRule {
                        layer: 0,
                        weight: 1.0,
                        bands: vec![],
                    },
                    MaterialRule {
                        layer: 2,
                        weight: 1.0,
                        bands: vec![Band {
                            input: Input::Water,
                            range: [0.0, 3.0],
                            fade: 2.0,
                            breakup: 1.0,
                        }],
                    },
                    MaterialRule {
                        layer: 5,
                        weight: 1.0,
                        bands: vec![Band {
                            input: Input::Slope,
                            range: [slope, 90.0],
                            fade: 4.0,
                            breakup: 2.0,
                        }],
                    },
                ],
            }),
        ],
    };
    let run = |r: &Recipe, store: &mut MemoryStore| {
        let (g, out) = r.graph().unwrap();
        let mut wanted = vec![out.heights];
        wanted.extend(&out.control);
        let e = g
            .eval(&r.lattice(), r.region(), r.seed, &wanted, store)
            .unwrap();
        let kinds: Vec<_> = e.ran.iter().map(|&n| g.stage(n).kind()).collect();
        (kinds, e.layers)
    };
    let mut store = MemoryStore::default();
    let (first, _) = run(&recipe(30.0), &mut store);
    assert_eq!(
        first,
        [
            "noise",
            "erosion",
            "thermal",
            "shore",
            "clamp",
            "water",
            "materials"
        ]
    );
    let (edited, layers) = run(&recipe(25.0), &mut store);
    // One node writes every page.
    assert_eq!(edited, ["materials"]);
    let (_, fresh) = run(&recipe(25.0), &mut MemoryStore::default());
    assert_eq!(layers, fresh);
    assert_ne!(layers, run(&recipe(30.0), &mut store).1);
}

/// Edit layers: editing one re-runs it and the stages after it only, as a
/// run from nothing gives; a flatten without a height and a cut hold on
/// the ground at the same metres whatever the seed and the samples.
#[test]
fn edit_layers_rerun_alone_and_hold_when_the_seed_changes() {
    use og_worldgen::edit::{Area, EditLayer, Op, Shape, Side};
    use og_worldgen::graph::MemoryStore;
    use og_worldgen::simulate::Fluvial;
    use og_worldgen::terrain::{Mask, NoiseSource, Recipe, Source, Step};
    let pad = Area {
        shape: Shape::Polygon {
            points: vec![[-30.0, -20.0], [25.0, -24.0], [28.0, 18.0], [-26.0, 22.0]],
        },
        falloff: 12.0,
    };
    let recipe = |seed: u32, columns: u32, raise: f32| Recipe {
        columns,
        rows: columns,
        size: [256.0, 256.0],
        seed,
        sea: None,
        control: None,
        holes: None,
        source: Source::Noise(NoiseSource {
            height: [0.0, 60.0],
            octaves: 5,
            frequency: 3.0,
            lacunarity: 2.0,
            gain: 0.5,
            warp: 0.2,
            mask: Mask::None,
        }),
        steps: vec![
            Step::Erosion(Fluvial {
                steps: 10,
                ..Default::default()
            }),
            Step::Edit(EditLayer {
                ops: vec![
                    Op::Flatten {
                        area: pad.clone(),
                        height: None,
                        strength: 1.0,
                        side: Side::Both,
                    },
                    Op::Hole {
                        area: Area {
                            shape: Shape::Circle {
                                centre: [80.0, -60.0],
                                radius: 9.0,
                            },
                            falloff: 0.0,
                        },
                    },
                ],
                ..Default::default()
            }),
            Step::Edit(EditLayer {
                ops: vec![Op::Raise {
                    area: Area {
                        shape: Shape::Path {
                            points: vec![[-100.0, 90.0], [100.0, 60.0]],
                            width: 8.0,
                        },
                        falloff: 6.0,
                    },
                    amount: raise,
                }],
                ..Default::default()
            }),
        ],
    };
    let run = |r: &Recipe, store: &mut MemoryStore| {
        let (g, out) = r.graph().unwrap();
        let mut wanted = vec![out.heights];
        wanted.extend(out.holes);
        let e = g
            .eval(&r.lattice(), r.region(), r.seed, &wanted, store)
            .unwrap();
        let kinds: Vec<_> = e.ran.iter().map(|&n| g.stage(n).kind()).collect();
        (kinds, e.layers)
    };
    let mut store = MemoryStore::default();
    let (first, _) = run(&recipe(9, 129, 3.0), &mut store);
    assert_eq!(first, ["noise", "erosion", "edit", "edit"]);
    let (edited, layers) = run(&recipe(9, 129, -2.0), &mut store);
    assert_eq!(edited, ["edit"]);
    assert_eq!(
        layers,
        run(&recipe(9, 129, -2.0), &mut MemoryStore::default()).1
    );

    // The pad is level and the hole cut at the same metres for any seed
    // and any sample count.
    for (seed, columns) in [(9, 129), (31, 129), (9, 97)] {
        let r = recipe(seed, columns, 3.0);
        let made = r.run(&mut MemoryStore::default(), &mut |_, _| {}).unwrap();
        // Metres about the centre, as the recipe's lattice places them.
        let cell = r.lattice().spacing[0];
        let half = f64::from(columns - 1) * cell * 0.5;
        let at = |c: u32, k: u32| [f64::from(c) * cell - half, f64::from(k) * cell - half];
        let level: Vec<f32> = (0..columns * columns)
            .filter(|i| {
                let [x, z] = at(i % columns, i / columns);
                pad.shape.distance(x, z) <= 0.0
            })
            .map(|i| made.heights[i as usize])
            .collect();
        assert!(level.len() > 100, "{} samples in the pad", level.len());
        assert!(
            level.iter().all(|h| *h == level[0]),
            "seed {seed}: the pad is not level"
        );
        let holes = made.holes.expect("the hole op cuts");
        let cut = |x: f64, z: f64| {
            let (c, k) = (((x + half) / cell) as u32, ((z + half) / cell) as u32);
            holes[(k * (columns - 1) + c) as usize] != 0
        };
        assert!(cut(80.0, -60.0) && !cut(80.0, -45.0) && !cut(-80.0, 60.0));
    }
}

/// A world grown on its -x and -z sides keeps its tiles' addresses, the
/// ground and the paint it had: every noise stays on its place.
#[test]
fn a_world_grown_before_its_start_keeps_its_ground() {
    use og_core::noise::{Fbm, NoiseKind};
    use og_worldgen::graph::NoStore;
    use og_worldgen::simulate::Thermal;
    use og_worldgen::terrain::{
        Band, Breakup, Detail, DetailBreakup, DetailNoise, DetailStep, Input, MaterialRule,
        Materials, Moisture, Recipe, Source, Tiled,
    };
    let fbm = |seed, wavelength: f32| Fbm {
        seed,
        kind: NoiseKind::Ridged,
        octaves: 3,
        frequency: 1.0 / wavelength,
        lacunarity: 2.0,
        gain: 0.5,
        ..Fbm::default()
    };
    let rule = |layer, bands| MaterialRule {
        layer,
        weight: 1.0,
        bands,
    };
    // Tiles of 32 cells of 2 m over macro cells of 8 m, `from` tiles from
    // where the ungrown world starts, its first tile at address `first`.
    let world = |from: [i64; 2], tiles: [u32; 2], first: [i32; 2]| {
        let [columns, rows] = tiles.map(|t| t * 8 + 1);
        let mut heights = Vec::new();
        for r in 0..rows {
            for c in 0..columns {
                let x = (from[0] * 8 + i64::from(c)) as f32;
                let z = (from[1] * 8 + i64::from(r)) as f32;
                heights.push(0.05 * x * x + 3.0 * z - 0.1 * x * z);
            }
        }
        Tiled {
            macro_level: Recipe {
                columns,
                rows,
                size: tiles.map(|t| t as f32 * 64.0),
                seed: 5,
                sea: None,
                control: None,
                holes: None,
                source: Source::Heights(heights.into()),
                steps: Vec::new(),
            },
            detail: Detail {
                tiles,
                first,
                samples: 33,
                noise: Some(DetailNoise {
                    fbm: fbm(3, 90.0),
                    amplitude: 6.0,
                    warp: 9.0,
                    altitude: [0.0, 0.0],
                    floor: 1.0,
                }),
                steps: vec![
                    DetailStep::Thermal(Thermal {
                        iterations: 4,
                        ..Default::default()
                    }),
                    DetailStep::Materials(Materials {
                        moisture: Moisture::default(),
                        convexity: 12.0,
                        exposure: [0.0, 1.0, 0.0],
                        breakup: Breakup {
                            wavelength: 24.0,
                            octaves: 3,
                        },
                        rules: vec![
                            rule(0, vec![]),
                            rule(
                                1,
                                vec![Band {
                                    input: Input::Slope,
                                    range: [20.0, 90.0],
                                    fade: 6.0,
                                    breakup: 4.0,
                                }],
                            ),
                        ],
                    }),
                ],
                breakup: Some(DetailBreakup {
                    fbm: fbm(6, 20.0),
                    amplitude: 1.5,
                    soil: 0.3,
                    slope: [15.0, 40.0],
                    scour: 0.5,
                }),
            },
        }
    };
    let tile = |w: &Tiled, at| {
        w.check().unwrap();
        let m = w.run_macro(&mut NoStore).unwrap();
        w.tile(&m, at, &mut NoStore).unwrap()
    };
    let before = tile(&world([0, 0], [3, 3], [-1, 1]), [0, 2]);
    let grown = [5, 4];
    let after = tile(&world([-2, -1], grown, [-3, 0]), [0, 2]);
    assert_eq!(after.region, before.region);
    assert_eq!(after.heights, before.heights);
    assert_eq!(after.control, before.control);
    let moved = tile(&world([-2, -1], grown, [-1, 1]), [2, 3]);
    assert_ne!(moved.heights, before.heights);
    assert_ne!(moved.control, before.control);
}

/// A tiled terrain: drainage on the macro map, detail on each tile with
/// the halo its steps reach. Neighbouring tiles made on their own share
/// their edge samples and control texels bit for bit, and the joined
/// world is those tiles. A river and a levelled plot that cross a tile
/// line keep their channel and their pad through the detail on both sides.
#[test]
fn tiles_agree_at_their_edges() {
    use og_core::noise::{Fbm, NoiseKind};
    use og_worldgen::corridor::{On, Part, Section, Under};
    use og_worldgen::graph::MemoryStore;
    use og_worldgen::place::Band;
    use og_worldgen::road::{Cost, Network, Roads};
    use og_worldgen::settle::{Plots, Sites};
    use og_worldgen::simulate::{Fluvial, Thermal};
    use og_worldgen::terrain::{
        Band as MaterialBand, Breakup, Detail, DetailBreakup, DetailNoise, DetailStep, Input, Mask,
        MaterialRule, Materials, Moisture, NoiseSource, Plot, Recipe, Source, Step, Tiled, Water,
    };
    // Materials over every input a tile reads past its edge: slope and
    // convexity (its box half), wetness and flow from the macro flow, the
    // macro distance to water, each with breakup noise.
    let mband = |input, range: [f32; 2]| MaterialBand {
        input,
        range,
        fade: 2.0,
        breakup: 1.0,
    };
    let materials = |rules: Vec<MaterialRule>| {
        DetailStep::Materials(Materials {
            moisture: Moisture::default(),
            convexity: 12.0,
            exposure: [0.0, 1.0, 0.0],
            breakup: Breakup {
                wavelength: 24.0,
                octaves: 3,
            },
            rules,
        })
    };
    let rule = |layer, bands| MaterialRule {
        layer,
        weight: 1.0,
        bands,
    };
    let world = Tiled {
        macro_level: Recipe {
            columns: 33,
            rows: 25,
            size: [960.0, 640.0],
            seed: 5,
            sea: Some(2.0),
            control: None,
            holes: None,
            source: Source::Noise(NoiseSource {
                height: [-10.0, 120.0],
                octaves: 5,
                frequency: 2.0,
                lacunarity: 2.0,
                gain: 0.5,
                warp: 0.3,
                mask: Mask::Island(0.5),
            }),
            steps: vec![
                Step::Erosion(Fluvial {
                    steps: 10,
                    ..Default::default()
                }),
                Step::Water(Water {
                    source: 15_000.0,
                    width: 6.0,
                    ..Default::default()
                }),
            ],
        },
        detail: Detail {
            tiles: [3, 2],
            first: [-1, -1],
            samples: 41,
            noise: Some(DetailNoise {
                fbm: Fbm {
                    seed: 3,
                    kind: NoiseKind::Ridged,
                    octaves: 4,
                    frequency: 1.0 / 90.0,
                    lacunarity: 2.0,
                    gain: 0.5,
                    ..Fbm::default()
                },
                amplitude: 6.0,
                warp: 20.0,
                altitude: [5.0, 60.0],
                floor: 0.3,
            }),
            steps: vec![
                DetailStep::Erosion(Fluvial {
                    steps: 8,
                    ..Default::default()
                }),
                DetailStep::Thermal(Thermal {
                    iterations: 4,
                    ..Default::default()
                }),
                materials(vec![
                    rule(0, vec![]),
                    rule(1, vec![mband(Input::Slope, [20.0, 90.0])]),
                    rule(2, vec![mband(Input::Convexity, [1.0, 100.0])]),
                    rule(3, vec![mband(Input::Wetness, [6.0, 100.0])]),
                    rule(5, vec![mband(Input::Water, [0.0, 3.0])]),
                ]),
            ],
            breakup: Some(DetailBreakup {
                fbm: Fbm {
                    seed: 6,
                    kind: NoiseKind::Ridged,
                    octaves: 3,
                    frequency: 1.0 / 20.0,
                    lacunarity: 2.0,
                    gain: 0.5,
                    ..Fbm::default()
                },
                amplitude: 1.5,
                soil: 0.3,
                slope: [15.0, 40.0],
                scour: 0.5,
            }),
        },
    };
    world.check().unwrap();
    let m = world.run_macro(&mut MemoryStore::default()).unwrap();
    assert!(m.river_length > 0.0, "the macro map carves rivers");
    agree(&world, &m, [-1, -1]);
    agree(&world, &m, [0, -1]);
    // A river across a tile line (x = 320 or 640, z = 320 lattice metres):
    // its channel holds its water on both sides, under the detail.
    let joined = world
        .run(&mut MemoryStore::default(), &mut |_, _| {})
        .unwrap();
    assert_eq!(joined.water, m.water);
    // Cut into tiles half as wide, the world is the same.
    let mut halves = world.clone();
    halves.detail.tiles = [6, 4];
    halves.detail.first = [-2, -2];
    halves.detail.samples = 21;
    let halved = halves
        .run(&mut MemoryStore::default(), &mut |_, _| {})
        .unwrap();
    assert!(halved.heights == joined.heights, "another ground");
    assert!(halved.control == joined.control, "another paint");
    let water = m.water.as_ref().expect("the macro water");
    // Each tile line: whether it is an x line, and where it stands.
    let lines = [(true, 320.0f32), (true, 640.0), (false, 320.0)];
    let (river, along_x, line) = water
        .rivers
        .iter()
        .find_map(|r| {
            r.stations.windows(2).find_map(|p| {
                lines.iter().find_map(|&(x, l)| {
                    let (va, vb) = if x {
                        (p[0].x, p[1].x)
                    } else {
                        (p[0].z, p[1].z)
                    };
                    ((va - l) * (vb - l) < 0.0).then_some((r, x, l))
                })
            })
        })
        .expect("a river across a tile line");
    let (cols, spacing) = (world.columns() as usize, world.lattice().spacing[0] as f32);
    let mut sides = [false; 2];
    for (k, &h) in joined.heights.iter().enumerate() {
        let q = [(k % cols) as f32 * spacing, (k / cols) as f32 * spacing];
        let c = if along_x { q[0] } else { q[1] };
        if (c - line).abs() > 40.0 {
            continue;
        }
        // The nearest centreline over every river: its water's level.
        let (d, level, ours) = water
            .rivers
            .iter()
            .flat_map(|r| r.stations.windows(2).map(move |p| (r, p)))
            .map(|(r, p)| {
                let (a, b) = (p[0], p[1]);
                let (dx, dz) = (b.x - a.x, b.z - a.z);
                let t = (((q[0] - a.x) * dx + (q[1] - a.z) * dz) / (dx * dx + dz * dz).max(1e-9))
                    .clamp(0.0, 1.0);
                let (px, pz) = (a.x + dx * t - q[0], a.z + dz * t - q[1]);
                let level = a.level + (b.level - a.level) * t;
                ((px * px + pz * pz).sqrt(), level, std::ptr::eq(r, river))
            })
            .fold((f32::MAX, 0.0, false), |m, v| if v.0 < m.0 { v } else { m });
        if d <= 0.5 * spacing {
            assert!(h <= level, "{h} above the river's water at {level}");
            if ours {
                sides[usize::from(c > line)] = true;
            }
        }
    }
    assert_eq!(sides, [true; 2], "the channel on both sides of the line");

    let band = |min, max, fade| Band { min, max, fade };
    let plots = Plots {
        seed: 2,
        radius: 400.0,
        width: [8.0, 12.0],
        depth: [10.0, 14.0],
        setback: 5.0,
        gap: 1.0,
        slope: 25.0,
        level: true,
        bank: 4.0,
    };
    let town = Tiled {
        macro_level: Recipe {
            columns: 81,
            rows: 81,
            size: [320.0, 320.0],
            seed: 9,
            sea: None,
            control: None,
            holes: None,
            source: Source::Noise(NoiseSource {
                height: [0.0, 30.0],
                octaves: 4,
                frequency: 2.0,
                lacunarity: 2.0,
                gain: 0.5,
                warp: 0.0,
                mask: Mask::None,
            }),
            steps: vec![
                Step::Roads(Roads {
                    points: vec![[-140.0, -140.0], [140.0, 130.0]],
                    sites: Some(Sites {
                        count: 2,
                        spacing: 120.0,
                        least: 0.1,
                        slope: band(0.0, 8.0, 8.0),
                        flatness: 30.0,
                        height: band(-1e6, 1e6, 0.0),
                        water: band(-1e10, 1e10, 0.0),
                    }),
                    paths: vec![],
                    landmarks: vec![],
                    vary: og_worldgen::vary::Vary {
                        wavelength: 30.0,
                        width: 0.3,
                        height: 0.6,
                        wander: 0.5,
                        ragged: 0.8,
                        bend: 1.0,
                        climb: 1.0,
                        mud: 1.0,
                        rock: 1.0,
                        ..Default::default()
                    },
                    surfaces: vec![],
                    network: Network {
                        cost: Cost {
                            step: 2,
                            reach: 3,
                            grade: 0.12,
                            slope: 4.0,
                            turn: 6.0,
                            hairpin: 30.0,
                            reuse: 0.3,
                            ford: 3.0,
                            bridge: 0.0,
                            bridge_cost: 8.0,
                            radius: 6.0,
                        },
                        loops: 0.0,
                        simplify: 1.0,
                    },
                    ford_at: 0.0,
                    deep_at: 0.0,
                    sea: None,
                    section: Section {
                        parts: [("deck", 2.5), ("shoulder", 1.0)]
                            .map(|(name, width)| Part {
                                name: name.into(),
                                width,
                                top: [0.0; 2],
                                layer: None,
                                on: On::All,
                                beside: Default::default(),
                            })
                            .to_vec(),
                        clearance: 0.0,
                        under: Under::Level,
                        cut: 1.0,
                        fill: 0.6,
                        reach: 12.0,
                        round: 1.5,
                        lower: true,
                        raise: true,
                    },
                    smooth: 20.0,
                    camber: 0.0,
                }),
                Step::Plots {
                    plots,
                    layer: Some(1),
                },
            ],
        },
        detail: Detail {
            tiles: [2, 2],
            first: [-1, -1],
            samples: 81,
            noise: Some(DetailNoise {
                fbm: Fbm {
                    seed: 4,
                    kind: NoiseKind::Perlin,
                    octaves: 4,
                    frequency: 1.0 / 60.0,
                    lacunarity: 2.0,
                    gain: 0.5,
                    ..Fbm::default()
                },
                amplitude: 4.0,
                warp: 0.0,
                altitude: [0.0, 0.0],
                floor: 1.0,
            }),
            breakup: None,
            steps: vec![
                DetailStep::Erosion(Fluvial {
                    steps: 8,
                    ..Default::default()
                }),
                DetailStep::Thermal(Thermal {
                    iterations: 4,
                    ..Default::default()
                }),
                materials(vec![rule(0, vec![mband(Input::Height, [-1e3, 1e3])])]),
            ],
        },
    };
    town.check().unwrap();
    let m = town.run_macro(&mut MemoryStore::default()).unwrap();
    agree(&town, &m, [-1, -1]);
    // A plot across the x = 0 or z = 0 tile line.
    let crosses = |p: &Plot, k: usize| {
        let (lo, hi) = p
            .footprint
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), q| {
                (lo.min(q[k]), hi.max(q[k]))
            });
        lo < -2.0 && hi > 2.0
    };
    let plot = *m
        .plots
        .iter()
        .find(|p| crosses(p, 0) || crosses(p, 1))
        .expect("a plot across a tile line");
    let line = if crosses(&plot, 0) { 0 } else { 1 };
    let owners: Vec<_> = [[-1, -1], [0, -1], [-1, 0], [0, 0]]
        .into_iter()
        .filter(|&at| town.owned(&m, at).1.contains(&plot))
        .collect();
    assert_eq!(owners.len(), 1, "one tile owns each plot");
    let inside = |q: [f32; 2]| {
        (0..4).all(|i| {
            let (a, b) = (plot.footprint[i], plot.footprint[(i + 1) % 4]);
            (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]) >= 0.0
        })
    };
    let joined = town
        .run(&mut MemoryStore::default(), &mut |_, _| {})
        .unwrap();
    let (cols, spacing) = (town.columns() as usize, town.lattice().spacing[0] as f32);
    let mut sides = [false; 2];
    for (k, &h) in joined.heights.iter().enumerate() {
        let q = [
            (k % cols) as f32 * spacing - 160.0,
            (k / cols) as f32 * spacing - 160.0,
        ];
        if inside(q) {
            assert!(
                (h - plot.height).abs() < 1e-3,
                "{h} on a pad at {}",
                plot.height
            );
            sides[usize::from(q[line] > 0.0)] = true;
        }
    }
    assert_eq!(joined.plots, m.plots);
    assert_eq!(
        sides, [true; 2],
        "the pad's samples on both sides of the line"
    );
}

/// Tile `at` and its +x and +z neighbours, each made on its own, share
/// their edge samples and control texels bit for bit, and the joined
/// world holds tile `at` as made.
fn agree(world: &og_worldgen::terrain::Tiled, m: &og_worldgen::terrain::Macro, at: [i32; 2]) {
    use og_worldgen::graph::MemoryStore;
    let tile = |at| world.tile(m, at, &mut MemoryStore::default()).unwrap();
    let side = world.detail.samples as usize;
    let (a, right, below) = (tile(at), tile([at[0] + 1, at[1]]), tile([at[0], at[1] + 1]));
    fn control(t: &og_worldgen::terrain::Tile, i: usize) -> &[u8] {
        &t.control.as_ref().unwrap()[i * 4..][..4]
    }
    for k in 0..side {
        let (e, w) = (k * side + side - 1, k * side);
        assert_eq!(
            a.heights[e].to_bits(),
            right.heights[w].to_bits(),
            "column at row {k}"
        );
        assert_eq!(control(&a, e), control(&right, w));
        let (s, n) = ((side - 1) * side + k, k);
        assert_eq!(
            a.heights[s].to_bits(),
            below.heights[n].to_bits(),
            "row at column {k}"
        );
        assert_eq!(control(&a, s), control(&below, n));
    }
    let joined = world
        .run(&mut MemoryStore::default(), &mut |_, _| {})
        .unwrap();
    let cols = world.columns() as usize;
    let [c0, r0] = [0, 1].map(|k| (at[k] - world.detail.first[k]) as usize * (side - 1));
    for j in 0..side {
        for i in 0..side {
            assert_eq!(
                joined.heights[(r0 + j) * cols + c0 + i].to_bits(),
                a.heights[j * side + i].to_bits()
            );
        }
    }
}

mod tracks;
mod volume;

/// A materials stage appended after the roads and plots (painting their
/// layer) leaves what they laid, and the heights under them, as they were
/// without it: no stage changes what an earlier stage made.
#[test]
fn a_trailing_materials_stage_changes_nothing_an_earlier_stage_laid() {
    use og_worldgen::corridor::{On, Part, Section, Under};
    use og_worldgen::graph::MemoryStore;
    use og_worldgen::place::Band;
    use og_worldgen::road::{Cost, Network, Roads};
    use og_worldgen::settle::{Plots, Sites};
    use og_worldgen::terrain::{
        Band as MaterialBand, Breakup, Input, Mask, MaterialRule, Materials, Moisture, NoiseSource,
        Recipe, Source, Step,
    };
    let band = |min, max, fade| Band { min, max, fade };
    let roads = Step::Roads(Roads {
        points: vec![[-140.0, -140.0], [140.0, 130.0]],
        sites: Some(Sites {
            count: 3,
            spacing: 90.0,
            least: 0.1,
            slope: band(0.0, 8.0, 8.0),
            flatness: 30.0,
            height: band(-1e6, 1e6, 0.0),
            water: band(-1e10, 1e10, 0.0),
        }),
        paths: vec![],
        landmarks: vec![],
        vary: Default::default(),
        surfaces: vec![],
        network: Network {
            cost: Cost {
                step: 2,
                reach: 3,
                grade: 0.12,
                slope: 4.0,
                turn: 6.0,
                hairpin: 30.0,
                reuse: 0.3,
                ford: 3.0,
                bridge: 0.0,
                bridge_cost: 8.0,
                radius: 6.0,
            },
            loops: 0.0,
            simplify: 1.0,
        },
        ford_at: 0.0,
        deep_at: 0.0,
        sea: None,
        section: Section {
            parts: [("deck", 2.5), ("shoulder", 1.0)]
                .map(|(name, width)| Part {
                    name: name.into(),
                    width,
                    top: [0.0; 2],
                    layer: None,
                    on: On::All,
                    beside: Default::default(),
                })
                .to_vec(),
            clearance: 0.0,
            under: Under::Level,
            cut: 1.0,
            fill: 0.6,
            reach: 12.0,
            round: 1.5,
            lower: true,
            raise: true,
        },
        smooth: 20.0,
        camber: 0.0,
    });
    let plots = Step::Plots {
        plots: Plots {
            seed: 2,
            radius: 400.0,
            width: [8.0, 12.0],
            depth: [10.0, 14.0],
            setback: 5.0,
            gap: 1.0,
            slope: 25.0,
            level: true,
            bank: 4.0,
        },
        layer: Some(1),
    };
    // Convexity reaches several samples past each one it classifies.
    let materials = Step::Materials(Materials {
        moisture: Moisture::default(),
        convexity: 24.0,
        exposure: [0.0, 1.0, 0.0],
        breakup: Breakup {
            wavelength: 32.0,
            octaves: 3,
        },
        rules: vec![MaterialRule {
            layer: 0,
            weight: 1.0,
            bands: vec![MaterialBand {
                input: Input::Convexity,
                range: [-1.0, 1.0],
                fade: 0.5,
                breakup: 0.0,
            }],
        }],
    });
    let recipe = |steps: Vec<Step>| Recipe {
        columns: 81,
        rows: 81,
        size: [320.0, 320.0],
        seed: 9,
        sea: None,
        control: None,
        holes: None,
        source: Source::Noise(NoiseSource {
            height: [0.0, 30.0],
            octaves: 4,
            frequency: 2.0,
            lacunarity: 2.0,
            gain: 0.5,
            warp: 0.0,
            mask: Mask::None,
        }),
        steps,
    };
    let run = |r: &Recipe| r.run(&mut MemoryStore::default(), &mut |_, _| {});
    let bare = run(&recipe(vec![roads.clone(), plots.clone()])).unwrap();
    assert!(!bare.plots.is_empty());
    let painted = run(&recipe(vec![roads, plots, materials])).unwrap();
    assert!(painted.control.is_some());
    assert_eq!(painted.plots, bare.plots);
    assert_eq!(painted.sites, bare.sites);
    assert_eq!(painted.heights, bare.heights);
}

/// Roads that meet at junctions stand on the ground their stage graded:
/// a later road running onto an earlier one's bed takes its height there,
/// so neither is left over the ground or under it where they meet.
#[test]
fn roads_that_meet_stand_on_the_ground_they_graded() {
    use og_worldgen::corridor::{On, Part, Section, Under};
    use og_worldgen::graph::MemoryStore;
    use og_worldgen::road::{Cost, Network, Roads};
    use og_worldgen::terrain::{Mask, NoiseSource, Recipe, Source, Step};
    let part = |name: &str, width, top| Part {
        name: name.into(),
        width,
        top,
        layer: None,
        on: On::All,
        beside: Default::default(),
    };
    let roads = Step::Roads(Roads {
        points: vec![[-55.0, -40.0], [48.0, -35.0], [10.0, 55.0], [-60.0, 50.0]],
        sites: None,
        paths: vec![],
        landmarks: vec![],
        vary: Default::default(),
        surfaces: vec![],
        network: Network {
            cost: Cost {
                step: 2,
                reach: 3,
                grade: 0.12,
                slope: 4.0,
                turn: 6.0,
                hairpin: 30.0,
                reuse: 0.3,
                ford: 3.0,
                bridge: 0.0,
                bridge_cost: 8.0,
                radius: 6.0,
            },
            loops: 0.0,
            simplify: 1.0,
        },
        ford_at: 0.0,
        deep_at: 0.0,
        sea: None,
        section: Section {
            parts: vec![
                part("carriageway", 2.5, [0.0, 0.0]),
                part("verge", 1.1, [0.0, 0.0]),
                part("shoulder", 0.9, [0.0, 0.0]),
            ],
            clearance: 0.0,
            under: Under::Level,
            cut: 1.0,
            fill: 1.5,
            reach: 12.0,
            round: 1.5,
            lower: true,
            raise: true,
        },
        smooth: 20.0,
        camber: 0.0,
    });
    let (n, size) = (161usize, 320.0f32);
    let recipe = Recipe {
        columns: n as u32,
        rows: n as u32,
        size: [size, size],
        seed: 42,
        sea: None,
        control: None,
        holes: None,
        source: Source::Noise(NoiseSource {
            height: [0.0, 40.0],
            octaves: 5,
            frequency: 1.8,
            lacunarity: 2.0,
            gain: 0.48,
            warp: 0.35,
            mask: Mask::None,
        }),
        steps: vec![roads],
    };
    let out = recipe
        .run(&mut MemoryStore::default(), &mut |_, _| {})
        .unwrap();
    assert!(out.roads.len() >= 3, "{} roads", out.roads.len());
    let cell = size / (n - 1) as f32;
    let ground = |x: f32, z: f32| {
        let (fx, fz) = ((x + size / 2.0) / cell, (z + size / 2.0) / cell);
        let (c, r) = (
            (fx.floor() as usize).min(n - 2),
            (fz.floor() as usize).min(n - 2),
        );
        let corners = [
            out.heights[r * n + c],
            out.heights[r * n + c + 1],
            out.heights[(r + 1) * n + c],
            out.heights[(r + 1) * n + c + 1],
        ];
        og_core::math::heightfield_triangle(corners, fx - c as f32, fz - r as f32).0
    };
    // Where roads meet: a station within 8 m of another road's.
    let meets = |k: usize, s: &[f32; 4]| {
        out.roads.iter().enumerate().any(|(j, other)| {
            j != k
                && other.stations.iter().any(|o| {
                    let (dx, dz) = (o[0] - s[0], o[2] - s[2]);
                    dx * dx + dz * dz < 64.0
                })
        })
    };
    let met = out
        .roads
        .iter()
        .enumerate()
        .flat_map(|(k, road)| road.stations.iter().map(move |s| (k, s)))
        .filter(|(k, s)| meets(*k, s))
        .count();
    assert!(met > 0, "no roads meet");
    let off: Vec<_> = out
        .roads
        .iter()
        .enumerate()
        .flat_map(|(k, road)| road.stations.iter().map(move |s| (k, s)))
        .filter(|(k, s)| meets(*k, s) && (s[1] - ground(s[0], s[2])).abs() > 0.25)
        .map(|(k, s)| (k, s[0], s[2], s[1] - ground(s[0], s[2])))
        .collect();
    assert!(
        off.is_empty(),
        "stations where roads meet off their ground (road, x, z, metres above): {off:?}"
    );
}

/// A smooth hillside of 50 degrees over an apron of 30 comes out gullied and
/// ledged on the steep part alone. Rock shows there, and the scree under it
/// coarsens towards the toe.
#[test]
fn a_steep_hillside_is_gullied_and_ledged_and_its_scree_coarsens_downhill() {
    use og_worldgen::steep::{Steep, steep};
    let region = Region {
        start: [0, 0],
        size: [181, 241],
        halo: 0,
    };
    // Down +z: 40 m of flat top, 80 m at 50 degrees, 60 m at 30, then flat.
    let [cliff, apron] = [1.1918, 0.5774];
    let down = |z: f32| cliff * (z - 40.0).clamp(0.0, 80.0) + apron * (z - 120.0).clamp(0.0, 60.0);
    let field = og_worldgen::Field::from_fn(region, |_, r| 200.0 - down(r as f32));
    let held: Vec<bool> = (0..region.len()).map(|i| i % 181 < 30).collect();
    let p = Steep {
        repose: 36.0,
        gully: 28.0,
        cut: 0.6,
        bed: 8.0,
        ledge: 0.9,
        strata: Default::default(),
    };
    let lattice = Lattice { spacing: [1.0; 2] };
    let run = |p: &Steep| steep(&lattice, &field, &held, p, 5);
    let made = run(&p);
    let at = |c: usize, r: usize| r * 181 + c;
    for r in (0..241).filter(|r| !(30..=130).contains(r)) {
        for c in 0..181 {
            assert_eq!(
                made.heights[at(c, r)],
                field.data[at(c, r)],
                "gentle ground at {c}, {r}"
            );
        }
    }
    assert!((0..region.len()).all(|i| !held[i] || made.heights[i] == field.data[i]));
    // Along a contour the ground rises and falls by metres; without gullies
    // it is the ledges' alone.
    let across = |of: &[f32]| {
        let row = |r: usize| (50..170).map(move |c| of[at(c, r)]);
        let spread = |r| row(r).fold(f32::MIN, f32::max) - row(r).fold(f32::MAX, f32::min);
        (60..100).map(spread).sum::<f32>() / 40.0
    };
    assert!(
        across(&made.heights) > 3.0,
        "gullies {}",
        across(&made.heights)
    );
    // Down the fall line treads lie far gentler than the hill and risers far
    // steeper.
    let ledged = run(&Steep { cut: 0.0, ..p }).heights;
    let falls: Vec<f32> = (50..170)
        .flat_map(|c| (60..100).map(move |r| (c, r)))
        .map(|(c, r)| ledged[at(c, r)] - ledged[at(c, r + 1)])
        .collect();
    let share = |is: &dyn Fn(f32) -> bool| {
        falls.iter().filter(|f| is(**f)).count() as f32 / falls.len() as f32
    };
    assert!(
        share(&|f| f < 0.6 * cliff) > 0.2,
        "treads {}",
        share(&|f| f < 0.6 * cliff)
    );
    assert!(
        share(&|f| f > 1.4 * cliff) > 0.1,
        "risers {}",
        share(&|f| f > 1.4 * cliff)
    );

    let mean = |of: &[f32], rows: std::ops::Range<usize>| {
        let n = (rows.len() * 120) as f32;
        rows.flat_map(|r| (50..170).map(move |c| of[at(c, r)]))
            .sum::<f32>()
            / n
    };
    assert!(
        mean(&made.bare, 60..100) > 0.5,
        "rock {}",
        mean(&made.bare, 60..100)
    );
    assert_eq!(mean(&made.bare, 135..175), 0.0);
    let [top, middle, toe] = [130..140, 145..155, 165..175].map(|r| mean(&made.coarse, r));
    assert!(
        top + 0.2 < middle && middle + 0.2 < toe,
        "{top} {middle} {toe}"
    );
}
