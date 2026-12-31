//! Whole towns stood without a cook: what holds of any seed's.

use glam::{DVec2, Vec3Swizzles as _};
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
                &l.sides,
                0.0,
                0,
                l.seed,
                &level,
            );
            made.ok().map(|(_, desc, made)| (desc, made))
        })
        .collect()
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
