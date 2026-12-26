//! A ribbon's contract: it covers the ground beside its line once. Round a
//! corner sharper than its width its inner side neither folds back over
//! itself nor leaves a hole.

use og_core::math::double::hypot;
use og_worldgen::spline::{self, Line, Ribbon, Station};

/// A line through `corners` (x, z) sampled every metre, each station
/// facing from the one before it to the one after: a river's course.
fn course(corners: &[[f64; 2]]) -> Line {
    let mut points = vec![corners[0]];
    for w in corners.windows(2) {
        let length = hypot(w[1][0] - w[0][0], w[1][1] - w[0][1]);
        let pieces = length.ceil() as usize;
        points.extend((1..=pieces).map(|k| {
            let t = k as f64 / pieces as f64;
            [
                w[0][0] + (w[1][0] - w[0][0]) * t,
                w[0][1] + (w[1][1] - w[0][1]) * t,
            ]
        }));
    }
    let mut distance = 0.0;
    let stations = (0..points.len())
        .map(|i| {
            let (a, b) = (
                points[i.saturating_sub(1)],
                points[(i + 1).min(points.len() - 1)],
            );
            let length = hypot(b[0] - a[0], b[1] - a[1]);
            if i > 0 {
                distance += hypot(
                    points[i][0] - points[i - 1][0],
                    points[i][1] - points[i - 1][1],
                );
            }
            Station {
                at: [points[i][0], 0.0, points[i][1]],
                forward: [(b[0] - a[0]) / length, (b[1] - a[1]) / length],
                distance,
            }
        })
        .collect();
    Line::from_stations(stations)
}

/// How far `p` lies from the polyline through `corners`.
fn off(corners: &[[f64; 2]], p: [f64; 2]) -> f64 {
    corners
        .windows(2)
        .map(|w| {
            let (d, q) = (
                [w[1][0] - w[0][0], w[1][1] - w[0][1]],
                [p[0] - w[0][0], p[1] - w[0][1]],
            );
            let t = ((q[0] * d[0] + q[1] * d[1]) / (d[0] * d[0] + d[1] * d[1])).clamp(0.0, 1.0);
            hypot(q[0] - d[0] * t, q[1] - d[1] * t)
        })
        .fold(f64::MAX, f64::min)
}

#[test]
fn a_ribbon_round_a_sharp_corner_covers_its_inside_once() {
    // A right turn, then a left one: 5 m of water with a skirt to 3.25 m
    // either side, round corners of no radius at all.
    let corners = [[0.0, -12.0], [0.0, 0.0], [12.0, 0.0], [12.0, 12.0]];
    let mesh = spline::ribbon(
        &course(&corners),
        &Ribbon {
            profile: vec![[-0.65, -0.35], [-0.5, 0.0], [0.5, 0.0], [0.65, -0.35]],
            u: Vec::new(),
            u_scale: 1.0,
            v_scale: 1.0,
            from: 0.0,
            to: 0.0,
            drape: false,
            grounded: Vec::new(),
            lift: 0.0,
            follow: Vec::new(),
            widths: vec![[0.0, 5.0]],
            v: Vec::new(),
        },
        None,
    )
    .unwrap();
    let at = |i: u32| {
        let p = &mesh.positions[i as usize * 3..];
        [f64::from(p[0]), f64::from(p[2])]
    };
    let triangles: Vec<[[f64; 2]; 3]> = mesh
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| t.map(at))
        .collect();
    let area = |[a, b, c]: [[f64; 2]; 3]| {
        ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2.0
    };
    // No face is turned over: each winds as the first does, or has no area.
    let winding = area(triangles[0]).signum();
    for t in &triangles {
        assert!(area(*t) * winding > -1e-6, "a face turned over: {t:?}");
    }
    // How many faces hold `p`, their edges `margin` wider (narrower below 0).
    let holding = |p: [f64; 2], margin: f64| {
        triangles
            .iter()
            .filter(|&&[a, b, c]| {
                let whole = area([a, b, c]) * winding;
                whole > 1e-9
                    && [[a, b], [b, c], [c, a]].iter().all(|&[s, e]| {
                        let length = hypot(e[0] - s[0], e[1] - s[1]).max(1e-9);
                        area([s, e, p]) * winding * 2.0 / length > -margin
                    })
            })
            .count()
    };
    // Every 0.2 m over the corners: nowhere under two faces, and all the
    // level water within 2 m of the line under one. (The outside of a
    // corner is cut straight across between its sections, so the water is
    // held to less than its 2.5 m half width there.)
    for i in 0..=140 {
        for j in 0..=99 {
            let p = [
                -6.0 + 0.2 * f64::from(i) + 0.013,
                -8.0 + 0.2 * f64::from(j) + 0.007,
            ];
            assert!(holding(p, -1e-3) <= 1, "two faces over {p:?}");
            if off(&corners, p) < 2.0 {
                assert!(holding(p, 1e-3) >= 1, "no face over {p:?}");
            }
        }
    }
}

/// A road cut anywhere at its stations is the road uncut: the two rows at
/// the cut are the same points, normals and uvs, on a bend, over a bumpy
/// ground, and where another road joins.
#[test]
fn a_road_cut_between_tiles_has_no_seam() {
    use og_worldgen::corridor::{On, Part, Section, Under};
    use og_worldgen::ground::Ground;
    use og_worldgen::pavement::{Pavement, Road};
    use og_worldgen::vary::{Shape, Vary};
    use og_worldgen::{Field, Lattice, Region};
    let part = |name: &str, width, top| Part {
        name: name.into(),
        width,
        top,
        layer: None,
        on: On::All,
        beside: Default::default(),
    };
    let section = Section {
        parts: vec![
            part("deck", 2.5, [0.1, 0.0]),
            part("verge", 1.5, [0.0, -0.1]),
        ],
        clearance: 0.05,
        under: Under::Level,
        cut: 1.0,
        fill: 0.5,
        reach: 8.0,
        round: 1.0,
        lower: true,
        raise: true,
    };
    let vary = Vary {
        wavelength: 12.0,
        width: 0.3,
        height: 0.5,
        wander: 0.5,
        ..Vary::EVEN
    };
    // A bend tighter than the section, and a road joining beside it.
    let road = |corners: &[[f64; 2]], bridges: Vec<[f64; 2]>| {
        let line = course(corners);
        Road {
            shape: Shape::new(&section, &vary, &line, &bridges, &[]),
            line,
            bridges,
            section: section.clone(),
            works: None,
        }
    };
    let roads = [
        road(
            &[[8.0, 8.0], [30.0, 10.0], [31.0, 30.0], [70.0, 33.0]],
            vec![[60.0, 72.0]],
        ),
        road(&[[34.0, 60.0], [34.0, 31.0]], vec![]),
    ];
    let field = Field {
        region: Region {
            start: [0, 0],
            size: [41, 41],
            halo: 0,
        },
        data: (0..41 * 41).map(|i| (i * 7 % 5) as f32 * 0.02).collect(),
    };
    let lattice = Lattice { spacing: [2.0; 2] };
    let pavement = Pavement::new(roads.to_vec());
    let rows = |i: usize, range: [f64; 2]| -> std::collections::BTreeSet<[u32; 9]> {
        let ground = Ground::new(&lattice, &field);
        let swept = pavement
            .sweep(i, range, ground, &|_| Some([1.0, 3.0]))
            .unwrap();
        let mut faces = std::collections::BTreeSet::new();
        for (_, m) in &swept {
            // By corner, so nothing hangs on how vertices are numbered.
            for &v in &m.indices {
                let v = v as usize;
                let mut row = [0; 9];
                for (to, from) in row.iter_mut().zip(
                    m.positions[v * 3..v * 3 + 3]
                        .iter()
                        .chain(&m.normals[v * 3..v * 3 + 3])
                        .chain(&m.uvs[v * 2..v * 2 + 2]),
                ) {
                    *to = from.to_bits();
                }
                faces.insert(row);
            }
        }
        faces
    };
    for (i, road) in roads.iter().enumerate() {
        let length = road.line.length();
        let whole = rows(i, [0.0, length]);
        for s in road.line.stations.iter().skip(1).step_by(3) {
            if s.distance >= length {
                continue;
            }
            let (a, b) = (rows(i, [0.0, s.distance]), rows(i, [s.distance, length]));
            let cut: std::collections::BTreeSet<_> = a.union(&b).copied().collect();
            assert!(
                cut == whole,
                "road {i} cut at {}: {} corners of {}",
                s.distance,
                cut.symmetric_difference(&whole).count(),
                whole.len()
            );
        }
    }
}

/// A road joining one on a slope meets its carriageway's edge at the edge's
/// own height, all across the cut.
#[test]
fn a_road_meets_the_edge_of_the_one_it_joins() {
    use og_worldgen::corridor::{On, Part, Section, Under};
    use og_worldgen::ground::Ground;
    use og_worldgen::pavement::{Pavement, Road};
    use og_worldgen::{Field, Lattice, Region};
    let section = Section {
        parts: [("deck", 2.5, [0.1, 0.0]), ("verge", 1.0, [0.0, -0.1])]
            .map(|(name, width, top)| Part {
                name: name.into(),
                width,
                top,
                layer: None,
                on: On::All,
                beside: Default::default(),
            })
            .into(),
        under: Under::Level,
        ..Section::default()
    };
    // The first climbs 1 in 8 along x; the second leaves it at 45 degrees.
    let road = |at: &dyn Fn(f64) -> [f64; 3]| {
        let stations: Vec<_> = (0..=30)
            .map(|k| at(f64::from(k)))
            .zip(0..)
            .map(|([x, y, z], k)| [x, y, z, f64::from(k)])
            .collect();
        Road::new(&stations, vec![], section.clone(), &Default::default(), &[]).unwrap()
    };
    let s = 0.5f64.sqrt();
    let pavement = Pavement::new(vec![
        road(&|d| [15.0 + d, d / 8.0, 20.0]),
        road(&|d| [30.0 + d * s, 15.0 / 8.0, 20.0 + d * s]),
    ]);
    let field = Field {
        region: Region {
            start: [0, 0],
            size: [41, 41],
            halo: 0,
        },
        data: vec![0.0; 41 * 41],
    };
    let lattice = Lattice { spacing: [2.0; 2] };
    let ground = Ground::new(&lattice, &field);
    let swept = pavement.sweep(1, [0.0, 30.0], ground, &|_| Some([1.0; 2]));
    let mut across = Vec::new();
    for (_, m) in swept.unwrap().iter().filter(|(name, _)| name == "deck") {
        let points = m.positions.as_chunks::<3>().0;
        for (p, n) in points.iter().zip(m.normals.as_chunks::<3>().0) {
            if n[1] > 0.5 && (p[2] - 22.5).abs() < 1e-3 {
                let edge = (p[0] - 15.0) / 8.0;
                assert!((p[1] - edge).abs() < 0.01, "{p:?}, the edge at {edge}");
                across.push(p[0]);
            }
        }
    }
    across.sort_by(f32::total_cmp);
    assert!(across.last().unwrap() - across[0] > 6.0, "{across:?}");
}
