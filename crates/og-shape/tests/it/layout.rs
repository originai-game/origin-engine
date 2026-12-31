//! A town's named streets through its blocks (`generators::layout`).

use glam::DVec2;
use og_core::math::double::{acos, sin};
use og_shape::generators::building::Sides;
use og_shape::generators::layout::{Layout, LayoutDesc, LotsDesc, Region, StreetDesc, layout};

/// Half the street with its pavements.
const HALF: f64 = 5.0;

fn plan(streets: &[&[[f64; 2]]]) -> Result<Layout, String> {
    layout(&LayoutDesc {
        seed: 3,
        region: Region::Area(vec![
            DVec2::new(-60.0, -40.0),
            DVec2::new(60.0, -40.0),
            DVec2::new(60.0, 40.0),
            DVec2::new(-60.0, 40.0),
        ]),
        grid: None,
        streets: streets
            .iter()
            .enumerate()
            .map(|(i, s)| StreetDesc {
                name: format!("s{i}"),
                points: s.iter().map(|p| DVec2::from_array(*p)).collect(),
                width: 6.0,
                sidewalk: 2.0,
            })
            .collect(),
        lots: LotsDesc {
            width: [7.0, 10.0],
            depth: [9.0, 12.0],
        },
        props: Vec::new(),
    })
}

/// How far `p` lies from a street's line.
fn away(p: DVec2, line: &[DVec2]) -> f64 {
    line.windows(2)
        .map(|w| {
            let e = w[1] - w[0];
            let t = ((p - w[0]).dot(e) / e.length_squared()).clamp(0.0, 1.0);
            p.distance(w[0] + e * t)
        })
        .fold(f64::INFINITY, f64::min)
}

/// Whether `p` lies half the street's width aside of one of its runs, each
/// taken to go on past its ends as far as a mitre here reaches.
fn fronts(p: DVec2, line: &[DVec2]) -> bool {
    line.windows(2).any(|w| {
        let e = (w[1] - w[0]).normalize();
        let t = (p - w[0]).dot(e);
        t > -1.5 * HALF
            && t < w[0].distance(w[1]) + 1.5 * HALF
            && (e.perp_dot(p - w[0]).abs() - HALF).abs() < 1e-6
    })
}

fn holds(poly: &[DVec2], p: DVec2) -> bool {
    (0..poly.len()).all(|i| {
        let a = poly[i];
        (poly[(i + 1) % poly.len()] - a).perp_dot(p - a) > 0.0
    })
}

#[test]
fn a_street_keeps_its_ground_where_it_bends_or_ends_inside_a_block() {
    let cases: [(&str, &[&[[f64; 2]]]); 6] = [
        ("across", &[&[[-60.0, -5.0], [60.0, 8.0]]]),
        ("bends", &[&[[-60.0, -20.0], [-5.0, -12.0], [25.0, 40.0]]]),
        ("ends", &[&[[-60.0, 3.0], [11.0, 6.0]]]),
        (
            "winds and ends",
            &[&[
                [-60.0, 10.0],
                [-30.0, 14.0],
                [-10.0, -8.0],
                [20.0, -6.0],
                [33.0, 17.0],
            ]],
        ),
        (
            "rings",
            &[&[
                [-30.0, -15.0],
                [28.0, -18.0],
                [31.0, 16.0],
                [-26.0, 12.0],
                [-30.0, -15.0],
            ]],
        ),
        (
            "meets another",
            &[
                &[[-60.0, -4.0], [60.0, 4.0]],
                &[[12.0, 1.0], [14.0, 18.0], [38.0, 24.0]],
            ],
        ),
    ];
    for (name, streets) in cases {
        let plan = plan(streets).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut lost = 0;
        for i in 0..480 {
            for j in 0..320 {
                let p = DVec2::new(-59.87 + f64::from(i) * 0.25, -39.87 + f64::from(j) * 0.25);
                let near = plan
                    .streets
                    .iter()
                    .map(|s| away(p, &s.points))
                    .fold(f64::INFINITY, f64::min);
                let blocks = plan
                    .blocks
                    .iter()
                    .filter(|b| holds(&b.poly.points, p))
                    .count();
                assert!(blocks <= 1, "{name}: {p} lies in {blocks} blocks");
                // Past an end, ground within half the street of it is a block's.
                let past_end = plan.streets.iter().any(|s| {
                    let n = s.points.len();
                    s.points[0].distance(s.points[n - 1]) > 0.1
                        && [
                            (s.points[0], s.points[1]),
                            (s.points[n - 1], s.points[n - 2]),
                        ]
                        .iter()
                        .any(|(end, inner)| (p - end).dot(end - inner) > -1e-6)
                });
                if near < HALF - 1e-6 && !past_end {
                    assert_eq!(blocks, 0, "{name}: a block covers the street at {p}");
                }
                lost += usize::from(near > HALF * 1.5 && blocks == 0);
            }
        }
        // (Points on the line between two blocks lie in neither.)
        assert!(
            lost < 40,
            "{name}: {lost} points far from a street are no block's"
        );
        assert!(plan.lots.len() > 12, "{name}: {} lots", plan.lots.len());
        for l in &plan.lots {
            for t in [0.02, 0.5, 0.98] {
                let p = l.footprint[0].lerp(l.footprint[1], t);
                let street = &plan.streets[l.street].points;
                assert!(
                    fronts(p, street),
                    "{name}: a lot's front at {p} is off its street"
                );
            }
        }
    }
}

#[test]
fn a_bend_too_tight_for_its_street_is_an_error_naming_the_place() {
    let back = plan(&[&[[-60.0, 0.0], [10.0, 0.0], [-40.0, 3.0]]]).unwrap_err();
    assert!(
        back.contains("`s0`") && back.contains("(10.0, 0.0)"),
        "{back}"
    );
    let short = plan(&[&[[-60.0, 0.0], [0.0, 0.0], [2.0, 3.0], [-5.0, 40.0]]]).unwrap_err();
    assert!(
        short.contains("`s0`") && short.contains("3.6 m long"),
        "{short}"
    );
}

/// Where two streets meet at whatever angle one lot fronts both, cut flat
/// where they meet sharply, and the lots line every street edge without a gap
/// or an overlap.
#[test]
fn one_lot_fronts_both_streets_at_a_corner() {
    for (degrees, slant) in [(90, 0.0), (65, 18.65), (50, 33.56), (30, 69.28)] {
        let name = format!("{degrees} degrees");
        let plan = plan(&[
            &[[-60.0, 0.0], [60.0, 0.0]],
            &[[-slant, -40.0], [slant, 40.0]],
        ])
        .unwrap();
        let mut flat = 0;
        for (b, block) in plan.blocks.iter().enumerate() {
            let (p, tags) = (&block.poly.points, &block.poly.streets);
            let n = p.len();
            let lots: Vec<_> = plan.lots.iter().filter(|l| l.block == b).collect();
            // Its lots' edges that face a street, along an edge of its own.
            let lined = |i: usize| -> f64 {
                let (a, c) = (p[i], p[(i + 1) % n]);
                let e = (c - a).normalize();
                let on = |q: DVec2| e.perp_dot(q - a).abs() < 1e-6;
                (lots.iter())
                    .flat_map(|l| {
                        let m = l.footprint.len();
                        (0..m).map(move |k| (l.footprint[k], l.footprint[(k + 1) % m], l.sides[k]))
                    })
                    .filter(|(q, r, side)| *side == Sides::Front && on(*q) && on(*r))
                    .map(|(q, r, _)| (r - q).dot(e))
                    .sum()
            };
            let corner = (0..n)
                .find(|&i| tags[i].is_some() && tags[(i + 1) % n].is_some())
                .expect("a block at the crossing");
            let at = p[(corner + 1) % n];
            let ways = [p[corner] - at, p[(corner + 2) % n] - at].map(DVec2::normalize);
            let between = acos(ways[0].dot(ways[1])).to_degrees();
            let theirs: Vec<_> = (lots.iter())
                .filter(|l| l.sides.iter().filter(|s| **s == Sides::Front).count() > 1)
                .collect();
            assert_eq!(
                theirs.len(),
                1,
                "{name}: lots at the corner of {between:.0}"
            );
            let fronts = theirs[0]
                .sides
                .iter()
                .filter(|s| **s == Sides::Front)
                .count();
            // A tip is cut half a lot's width across.
            let cut = if between < 60.0 {
                assert_eq!(fronts, 3, "{name}: the tip is cut");
                flat += 1;
                3.5 / 2.0 / sin((between / 2.0).to_radians())
            } else {
                assert_eq!(fronts, 2, "{name}: at {between:.0} it is not");
                0.0
            };
            for i in [corner, (corner + 1) % n] {
                let long = p[i].distance(p[(i + 1) % n]);
                assert!(
                    (lined(i) + cut - long).abs() < 1e-6,
                    "{name}: lots line {} m of {long}",
                    lined(i)
                );
            }
            for i in 0..200 {
                for j in 0..200 {
                    let q = DVec2::new(-59.9 + f64::from(i) * 0.6, -39.9 + f64::from(j) * 0.4);
                    let over = lots.iter().filter(|l| holds(&l.footprint, q)).count();
                    assert!(over <= 1, "{name}: {over} lots at {q}");
                }
            }
        }
        assert_eq!(flat, if degrees < 60 { 2 } else { 0 }, "{name}");
    }
}
