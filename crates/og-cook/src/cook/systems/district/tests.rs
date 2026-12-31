//! Whole towns stood without a cook: what holds of any seed's.

use glam::{DVec2, DVec3, Vec3, Vec3Swizzles as _};
use og_shape::generators::building as b;
use og_shape::generators::layout::{self, Layout, LayoutDesc, LotsDesc, Region, StreetDesc};
use serde_json::json;

use super::build::lattice;
use super::buildings::{Rule, raise};

/// Streets that cross at `slant` metres aside over the town's depth, and a
/// third that ends in one of them.
fn town(seed: u64, slant: f64) -> Layout {
    let street = |name: &str, points: &[[f64; 2]]| StreetDesc {
        name: name.into(),
        points: points.iter().map(|p| DVec2::from_array(*p)).collect(),
        width: 7.0,
        sidewalk: 2.5,
    };
    let desc = LayoutDesc {
        seed,
        region: Region::Area(
            [[-90.0, -70.0], [90.0, -70.0], [90.0, 70.0], [-90.0, 70.0]]
                .map(DVec2::from_array)
                .to_vec(),
        ),
        grid: None,
        streets: vec![
            street("east", &[[-90.0, 0.0], [90.0, 6.0]]),
            street("north", &[[-slant, -70.0], [slant, 70.0]]),
            street("lane", &[[45.0, 4.5], [52.0, 70.0]]),
        ],
        lots: LotsDesc {
            width: [7.0, 11.0],
            depth: [11.0, 14.0],
        },
        props: Vec::new(),
    };
    layout::layout(&desc).unwrap()
}

/// A house of two storeys with rooms in it: a door and windows to the street,
/// windows behind, its other walls blank.
fn house() -> Rule {
    let opening = |width: f64, height: f64, sill: f64| json!({"width": width, "height": height, "sill": sill, "rise": 0, "kind": 0, "depth": 0.1});
    let desc = json!({
        "foundation": {"level": "highest", "height": 0, "plinth": 0.02, "depth": 0.5},
        "storeys": [{"height": 3.2, "inset": 0, "slab": 0}, {"height": 2.8, "inset": 0, "slab": 0.25}],
        "wall": 0.3,
        "openings": [opening(1.0, 1.5, 0.8), opening(1.0, 2.2, 0.0)],
        "facades": [
            {"parts": [{"size": "repeat", "length": 2.3, "opening": 0}]},
            {"parts": [{"size": "abs", "length": 3, "opening": 1}, {"size": "repeat", "length": 2.3, "opening": 0}]},
            {"parts": [{"size": "fill", "length": 1, "opening": null}]},
        ],
        "uses": [
            {"facade": 0, "from": 0, "to": 1, "sides": "all"},
            {"facade": 2, "from": 0, "to": 1, "sides": "sides"},
            {"facade": 1, "from": 0, "to": 0, "sides": "front"},
        ],
        "interior": {"rooms": [1, 1], "partition": 0.12, "door": 1, "loops": 0, "stairs": null, "furnish": []},
        "roof": {"kind": "gable", "angle": 42, "upper": 0, "rise": 0, "overhang": 0.3, "thickness": 0.18, "parapet": 0, "coping": 0},
        "steps": {"riser": 0, "tread": 0.3, "margin": 0},
        "courses": [],
    });
    let desc: crate::cook::source_schemas::desc::Desc<og_api::wire::BuildingDesc> =
        serde_json::from_value(desc).unwrap();
    Rule {
        weight: 1.0,
        area: None,
        frontage: None,
        slope: None,
        setback: Some([0.0, 0.0, 2.0]),
        building: og_generation::building_of(&desc.0).unwrap(),
    }
}

/// What stands on each of a town's lots.
fn stand(plan: &Layout) -> Vec<Option<(b::Building, b::Built)>> {
    let rule = house();
    let level = |q: &[DVec2]| lattice(q, 1.0, &|_| 0.0);
    (plan.lots.iter())
        .map(|l| {
            let made = raise(
                &[(0, &rule)],
                &l.footprint,
                (&l.sides, &l.joined),
                0.0,
                0,
                l.seed,
                &level,
            );
            made.ok().map(|(_, desc, made)| (desc, made))
        })
        .collect()
}

/// Twice a polygon's area, its sign which way round it runs.
fn area(q: &[DVec2]) -> f64 {
    (0..q.len())
        .map(|i| q[i].perp_dot(q[(i + 1) % q.len()]))
        .sum()
}

fn away(p: DVec2, a: DVec2, c: DVec2) -> f64 {
    let t = ((p - a).dot(c - a) / a.distance_squared(c)).clamp(0.0, 1.0);
    p.distance(a + (c - a) * t)
}

/// Where two lots part at a street their houses meet: neither is set back
/// from the other there, and neither opens on the other's wall.
#[test]
fn houses_meet_at_the_street_and_open_on_no_neighbour() {
    let mut met = 0;
    for (seed, slant) in (1..=6).flat_map(|s| [(s, 0.0), (s, 45.0)]) {
        let plan = town(seed, slant);
        let stood = stand(&plan);
        let name = |k: usize| format!("seed {seed}, slant {slant}: lot {k}");
        for (i, one) in plan.lots.iter().enumerate() {
            let (n, block) = (one.footprint.len(), &plan.blocks[one.block].poly);
            for (j, other) in plan.lots.iter().enumerate() {
                if i == j || one.block != other.block {
                    continue;
                }
                for k in 0..n {
                    // An end of its edge on a street, and the other's too.
                    let (p, q) = (one.footprint[k], one.footprint[(k + 1) % n]);
                    let shared = |p: DVec2| {
                        let m = other.footprint.len();
                        (0..m).any(|e| {
                            away(p, other.footprint[e], other.footprint[(e + 1) % m]) < 1e-6
                        })
                    };
                    let street = |p: DVec2| {
                        (0..block.len()).any(|e| {
                            let ends = (block.points[e], block.points[(e + 1) % block.len()]);
                            block.streets[e].is_some() && away(p, ends.0, ends.1) < 1e-6
                        })
                    };
                    let ends = [p, q].map(|p| street(p) && shared(p));
                    if ends[0] == ends[1] || !shared(p.lerp(q, 0.05)) || !shared(p.lerp(q, 0.95)) {
                        continue;
                    }
                    let Some((desc, made)) = &stood[i] else {
                        continue;
                    };
                    let at = if ends[0] { p } else { q };
                    let gap = (desc.footprint.iter())
                        .map(|c| c.distance(at))
                        .fold(f64::INFINITY, f64::min);
                    assert!(
                        gap < 1e-6,
                        "{} is {gap:.2} m short of lot {j} at {at}",
                        name(i)
                    );
                    met += 1;
                    for o in &made.outward {
                        let wall = away(o.position.xz(), p, q);
                        let (sin, cos) = o.yaw.sin_cos();
                        let faces = (q - p).normalize().dot(DVec2::new(sin, cos)).abs() < 1e-6;
                        assert!(
                            !faces || wall > 0.05,
                            "{} has an opening on lot {j} at {}",
                            name(i),
                            o.position
                        );
                    }
                }
            }
        }
    }
    assert!(met > 500, "{met} shared walls");
}

/// The house at a corner has a door on each of its streets and rooms behind
/// them, whatever the corner's angle.
#[test]
fn a_corners_house_opens_on_both_its_streets() {
    let mut corners = 0;
    for (seed, slant) in (1..=6).flat_map(|s| [(s, 0.0), (s, 45.0)]) {
        let plan = town(seed, slant);
        for (k, (lot, stood)) in plan.lots.iter().zip(stand(&plan)).enumerate() {
            let (q, n) = (&lot.footprint, lot.footprint.len());
            let long = |i: &usize| q[*i].distance(q[(i + 1) % n]) > 6.0;
            let fronts: Vec<usize> = (0..n)
                .filter(|&i| lot.sides[i] == b::Sides::Front)
                .collect();
            if fronts.len() < 2 {
                continue;
            }
            let name = format!("seed {seed}, slant {slant}: corner lot {k}");
            let (_, made) = stood.unwrap_or_else(|| panic!("{name} stands empty"));
            assert!(!made.rooms.is_empty(), "{name} has no rooms");
            for i in fronts.into_iter().filter(long) {
                let door = made.outward.iter().any(|o| {
                    o.r#use == b::OutwardUse::Door
                        && away(o.position.xz(), q[i], q[(i + 1) % n]) < 0.05
                });
                assert!(door, "{name} has no door on its edge {i}");
            }
            corners += 1;
        }
    }
    assert!(corners > 60, "{corners} corners");
}

/// A rule's houses in a row, each its own height and roof.
fn row() -> Vec<Rule> {
    let kinds = [
        (b::RoofKind::Gable, 42.0, 2),
        (b::RoofKind::Hip, 27.0, 3),
        (b::RoofKind::Mansard, 68.0, 1),
        (b::RoofKind::Hip, 40.0, 1),
        (b::RoofKind::Gable, 48.0, 1),
        (b::RoofKind::Gambrel, 60.0, 2),
        (b::RoofKind::Flat, 0.0, 2),
    ];
    let of = |(kind, angle, upper): (b::RoofKind, f64, usize)| {
        let mut rule = house();
        let d = &mut rule.building;
        let above = d.storeys.pop().expect("a storey");
        d.storeys.extend((0..upper).map(|_| above.clone()));
        d.uses
            .iter_mut()
            .for_each(|u| u.to = u.to.min(upper as u32));
        (d.uses.iter_mut().filter(|u| u.to > 0)).for_each(|u| u.to = upper as u32);
        d.interior = None;
        d.roof.kind = kind;
        d.roof.angle = angle;
        d.roof.upper = 20.0;
        d.roof.rise = 2.0;
        d.courses = vec![b::Course {
            label: "cornice".into(),
            from: upper as u32,
            to: upper as u32,
            bottom: 2.4,
            height: 0.3,
            projection: 0.28,
        }];
        d.quoins = (kind == b::RoofKind::Mansard).then_some(b::Quoins {
            long: 0.6,
            short: 0.35,
            height: 0.32,
            gap: 0.02,
            projection: 0.04,
        });
        if kind == b::RoofKind::Flat {
            (d.roof.parapet, d.roof.coping) = (0.8, 0.12);
        }
        rule
    };
    kinds.map(of).into()
}

/// Houses that share a wall keep their roofs and trim to themselves, in life
/// and in a style: whatever their heights and roofs, no part of one's is over
/// or in the other's walls or roof, and each reaches the wall they share.
#[test]
fn no_roof_reaches_into_the_house_next_door() {
    const ROOF: [&str; 7] = [
        "roof", "gable", "eave", "fascia", "coping", "cornice", "quoin",
    ];
    // A hair for the shared wall itself.
    const HAIR: f64 = 0.005;
    let styled = og_core::form::Form {
        roundness: 0.4,
        simplicity: 0.6,
        exaggeration: 0.4,
    };
    let level = |q: &[DVec2]| lattice(q, 1.0, &|_| 0.0);
    let mut met = 0;
    for (seed, slant, form) in [
        (1, 0.0, og_core::form::Form::LIFE),
        (2, 45.0, og_core::form::Form::LIFE),
        (1, 0.0, styled),
        (2, 45.0, styled),
    ] {
        let mut rules = row();
        rules.iter_mut().for_each(|r| r.building.form = form);
        let plan = town(seed, slant);
        // Each lot's walls, its roof's triangles and its cornice's corners.
        type Stood = (Vec<DVec2>, Vec<[DVec3; 3]>, Vec<DVec2>, f64);
        let stood: Vec<Option<Stood>> = (plan.lots.iter().enumerate())
            .map(|(k, l)| {
                let rule = &rules[k % rules.len()];
                let sides = (&l.sides[..], &l.joined[..]);
                let of = raise(&[(0, rule)], &l.footprint, sides, 0.0, 0, l.seed, &level);
                let (_, desc, made) = of.ok()?;
                let at = |p: [f32; 3]| Vec3::from(p).as_dvec3();
                let roof = (made.parts.iter())
                    .filter(|(label, _)| ROOF.contains(&&**label))
                    .flat_map(|(_, m)| {
                        (m.indices.as_chunks::<3>().0.iter())
                            .map(|t| t.map(|i| at(m.positions[i as usize])))
                    })
                    .collect();
                let cornice = (made.parts.iter())
                    .filter(|(label, _)| label == "cornice")
                    .flat_map(|(_, m)| m.positions.iter().map(|p| at(*p).xz()))
                    .collect();
                Some((desc.footprint, roof, cornice, made.top))
            })
            .collect();
        // How far inside a convex polygon a point is.
        let inside = |q: &[DVec2], p: DVec2| {
            let mid = q.iter().copied().sum::<DVec2>() / q.len() as f64;
            (0..q.len())
                .map(|i| {
                    let (a, c) = (q[i], q[(i + 1) % q.len()]);
                    let n = (c - a).normalize_or_zero().perp();
                    (p - a).dot(n) * (mid - a).dot(n).signum()
                })
                .fold(f64::INFINITY, f64::min)
        };
        let points = |t: &[DVec3; 3]| {
            let t = t.map(|p| p.xz());
            (0..=6).flat_map(move |i| {
                (0..=6 - i).map(move |j| {
                    let (u, v) = (f64::from(i) / 6.0, f64::from(j) / 6.0);
                    t[0] + (t[1] - t[0]) * u + (t[2] - t[0]) * v
                })
            })
        };
        for (i, lot) in plan.lots.iter().enumerate() {
            let Some((own, roof, cornice, top)) = &stood[i] else {
                continue;
            };
            let q = &lot.footprint;
            for (j, other) in plan.lots.iter().enumerate() {
                let Some((walls, over, ..)) = &stood[j] else {
                    continue;
                };
                // No roof stands out so far.
                let near = |p: &DVec2| inside(&other.footprint, *p) > -2.0;
                if i == j {
                    continue;
                }
                let name = format!("seed {seed}, slant {slant}, {form:?}: lot {i}'s roof");
                for p in roof.iter().flat_map(points).filter(near) {
                    let deep = inside(walls, p);
                    assert!(
                        deep < HAIR,
                        "{name} is {deep:.3} m in lot {j}'s walls at {p}"
                    );
                    // One that stands upright is over nothing.
                    let under = (over.iter().map(|t| t.map(|p| p.xz())))
                        .filter(|[a, c, d]| (c - a).perp_dot(d - a).abs() > 1e-3)
                        .map(|t| inside(&t, p))
                        .fold(f64::NEG_INFINITY, f64::max);
                    assert!(under < HAIR, "{name} is {under:.3} m in lot {j}'s at {p}");
                }
            }
            // No wall lets the sky in under its roof.
            let hit = |from: DVec3, way: DVec3| {
                (roof.iter())
                    .filter_map(|[a, b, c]| {
                        let (u, v) = (*b - *a, *c - *a);
                        let p = way.cross(v);
                        let det = u.dot(p);
                        let s = (from - *a).dot(p) / det;
                        let r = (from - *a).cross(u);
                        let (t, far) = (way.dot(r) / det, v.dot(r) / det);
                        let on = s >= -1e-6 && t >= -1e-6 && s + t <= 1.0 + 1e-6;
                        (det < -1e-12 && on && far > 0.0).then_some(far)
                    })
                    .reduce(f64::min)
            };
            let mid = own.iter().copied().sum::<DVec2>() / own.len() as f64;
            // A flat roof lies behind its parapet.
            let flat = rules[i % rules.len()].building.roof.kind == b::RoofKind::Flat;
            for k in (0..own.len()).filter(|_| !flat) {
                let (a, c) = (own[k], own[(k + 1) % own.len()]);
                let n = (c - a).normalize().perp();
                let out = n * (a - mid).dot(n).signum();
                for t in 1..60 {
                    let p = a.lerp(c, f64::from(t) / 60.0) - out * 0.02;
                    let foot = DVec3::new(p.x, *top + 1e-3, p.y);
                    let name =
                        format!("seed {seed}, slant {slant}, {form:?}: lot {i}, wall {k} at {p}");
                    let rise = hit(foot, DVec3::Y);
                    let rise = rise.unwrap_or_else(|| panic!("{name} has no roof over it"));
                    // Lower, a slope starts there.
                    if rise < 0.3 {
                        continue;
                    }
                    let shut = hit(foot + DVec3::Y * (rise / 2.0), out.extend(0.0).xzy());
                    assert!(
                        shut.is_some_and(|d| d < 1.5),
                        "{name} is open {rise:.2} m under the roof"
                    );
                }
            }
            // Along a street its cornice stands out as far at either end.
            for k in (0..q.len()).filter(|k| lot.sides[*k] == b::Sides::Front) {
                let (a, c) = (q[k], q[(k + 1) % q.len()]);
                if !([a, c].iter()).all(|p| own.iter().any(|w| w.distance(*p) < 1e-6)) {
                    continue;
                }
                let e = (c - a).normalize();
                let out = |p: &DVec2| -(*p - a).dot(e.perp()) * area(own).signum();
                let far = cornice.iter().map(out).fold(0.0, f64::max);
                for end in [a, c] {
                    let there = (cornice.iter().filter(|p| (**p - end).dot(e).abs() < 1.0))
                        .map(out)
                        .fold(0.0, f64::max);
                    assert!(
                        there > 0.9 * far,
                        "seed {seed}: lot {i}'s cornice is {there:.2} m out at {end}, not {far:.2}"
                    );
                }
            }
            for k in (0..q.len()).filter(|k| lot.joined[*k] && lot.sides[*k] == b::Sides::Sides) {
                let (a, c) = (q[k], q[(k + 1) % q.len()]);
                // A setback behind may leave no wall along it.
                if own.iter().filter(|p| away(**p, a, c) < 1e-6).count() < 2 {
                    continue;
                }
                let gap = (roof.iter().flatten())
                    .map(|p| away(p.xz(), a, c))
                    .fold(f64::INFINITY, f64::min);
                assert!(
                    gap < HAIR,
                    "seed {seed}: lot {i}'s roof stops {gap:.3} m short"
                );
                met += 1;
            }
        }
    }
    assert!(met > 100, "{met} shared walls");
}
