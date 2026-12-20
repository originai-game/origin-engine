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
