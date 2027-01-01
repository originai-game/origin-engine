//! What stands in a dungeon's chambers, by what each is for: made of its own
//! stone and iron here, or things of the [`Kit`]. A door is in the middle of
//! a wall, so all keep clear of the ways between those.
use super::dungeon::{Chamber, Placed};
use super::hewn::{DEPTH, Mass, Room, block, join};
use super::vault::{self, Place};
use super::*;
use og_core::hash::splitmix64;
use og_core::math::double::atan2;

/// How deep and how high a cell is, how far from the middle of its chamber it
/// ends, and the way into it.
const CELL_DEEP: f64 = 1.95;
const CELL_FROM: f64 = 1.9;
const CELL_WAY: f64 = 0.95;

/// Adds to `mass` what is made for chamber `c`, and says which things of the
/// kit stand in it: where, and which way each faces.
pub(super) fn furnish(
    mass: &mut Mass,
    c: &Placed,
    room: &Room,
    seed: u64,
) -> Vec<(&'static str, DVec3, f64)> {
    let form = mass.form;
    let long = room.size.x >= room.size.y;
    let half = (if long {
        room.size
    } else {
        DVec2::new(room.size.y, room.size.x)
    }) / 2.0;
    // `a` along the chamber and `b` across it, from its middle.
    let plane = |a: f64, b: f64| {
        if long {
            DVec2::new(a, b)
        } else {
            DVec2::new(b, a)
        }
    };
    let at = |a: f64, b: f64, y: f64| {
        let p = room.middle + plane(a, b);
        DVec3::new(p.x, y - DEPTH, p.y)
    };
    let facing = |a: f64, b: f64| {
        let d = plane(a, b);
        atan2(d.x, d.y)
    };
    let quarters = [(1.0, 1.0), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0)];
    let mut out = Vec::new();
    match c.of {
        Chamber::Entry | Chamber::Hall => {}
        Chamber::Guardroom => {
            let (a, b) = (half.x * 0.52, half.y * 0.55);
            out.push(("table", at(a, b, 0.0), facing(0.0, 1.0)));
            out.push(("stool", at(a - 0.35, b - 0.65, 0.0), facing(0.0, 1.0)));
            out.push(("stool", at(a + 1.0, b, 0.0), facing(-1.0, 0.0)));
            out.push(("chest", at(-a, 0.35 - half.y, 0.0), facing(0.0, 1.0)));
            out.push(("barrel", at(0.45 - half.x, half.y - 0.45, 0.0), 0.0));
        }
        Chamber::Cells => {
            let deep = CELL_DEEP.min(half.y - 1.0);
            for (n, (sa, sb)) in quarters.into_iter().enumerate() {
                let front = sb * (half.y - deep);
                let tall = c.of.height();
                let gate = (CELL_FROM + half.x) / 2.0;
                let iron = mass.parts.entry("iron").or_default();
                let mut walls = Vec::new();
                for [p, q] in [
                    [(CELL_FROM, half.y * sb), (CELL_FROM, front)],
                    [(CELL_FROM, front), (gate - CELL_WAY / 2.0, front)],
                    [(gate + CELL_WAY / 2.0, front), (half.x, front)],
                    // The gate stands open, into the cell.
                    [
                        (gate + CELL_WAY / 2.0, front),
                        (gate + CELL_WAY / 2.0, front + sb * (CELL_WAY - 0.06)),
                    ],
                ] {
                    walls.push([p, q].map(|(a, b)| at(sa * a, b, 0.0)));
                }
                for (k, [p, q]) in walls.into_iter().enumerate() {
                    let tall = if k == 3 { 2.15 } else { tall };
                    vault::bars(iron, p, q, tall, form);
                    let thick = DVec3::new(0.03, 0.0, 0.03);
                    let (lo, hi) = (p.min(q) - thick, p.max(q) + thick);
                    join(&mut mass.solid, &block(lo, hi + DVec3::Y * tall));
                }
                if n < 3 {
                    let wall = sb * (half.y - 0.3);
                    out.push((
                        "bench",
                        at(sa * (CELL_FROM + 1.15), wall, 0.0),
                        facing(0.0, -sb),
                    ));
                }
            }
        }
        Chamber::Crypt => {
            for (n, (sa, sb)) in quarters.into_iter().enumerate() {
                let turned = if long {
                    std::f64::consts::FRAC_PI_2
                } else {
                    0.0
                };
                let foot = at(sa * half.x * 0.56, sb * (half.y - 0.85), 0.0);
                let place = Place::new(foot, turned);
                let stone = mass.parts.entry("pillar").or_default();
                vault::coffin(stone, &place, form, splitmix64(seed ^ (n as u64 + 70)));
                let size = plane(1.18, 0.5);
                let reach = DVec3::new(size.x, 0.0, size.y);
                join(
                    &mut mass.solid,
                    &block(foot - reach, foot + reach.with_y(0.93)),
                );
            }
        }
        Chamber::Store => {
            for (n, (sa, sb)) in quarters.into_iter().enumerate() {
                let mut put = |name, a: f64, b: f64| {
                    let p = at(sa * (half.x - a), sb * (half.y - b), 0.0);
                    out.push((name, p, facing(0.0, -sb)));
                };
                if n % 2 == 0 {
                    put("barrel", 0.42, 0.42);
                    put("barrel", 1.12, 0.44);
                    put("barrel", 0.46, 1.12);
                } else {
                    put("crate", 0.5, 0.4);
                    put("crate", 1.3, 0.38);
                    put("sack", 0.4, 1.05);
                }
            }
        }
        Chamber::Shrine => {
            // Before a wall without a door, else in a corner's quarter.
            let ways = [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)];
            let free = ways.into_iter().find(|(a, b)| {
                let wall = at(a * half.x, b * half.y, 0.0);
                let wall = DVec2::new(wall.x, wall.z);
                room.doors.iter().all(|d| d.distance(wall) > 1.0)
            });
            let ((a, b), aside) = free.map_or(((0.0, -1.0), half.x * 0.52), |w| (w, 0.0));
            let foot = at(a * (half.x - 1.0) + aside, b * (half.y - 1.0), 0.0);
            let yaw = facing(-a, -b);
            let place = Place::new(foot, yaw);
            let stone = mass.parts.entry("pillar").or_default();
            vault::altar(stone, &place, form, splitmix64(seed ^ 90));
            for (wide, deep, y) in [
                (1.35, 0.85, [0.0, 0.15]),
                (0.92, 0.45, [0.15, vault::ALTAR]),
            ] {
                let p = [(-1.0, -1.0), (1.0, 1.0)]
                    .map(|(s, t)| place.point(DVec3::new(s * wide, 0.0, t * deep)));
                let (lo, hi) = (p[0].min(p[1]), p[0].max(p[1]));
                join(
                    &mut mass.solid,
                    &block(lo + DVec3::Y * y[0], hi + DVec3::Y * y[1]),
                );
            }
            for x in [-0.68, 0.68] {
                let top = place.point(DVec3::new(x, vault::ALTAR, 0.0));
                out.push(("candlestick", top, yaw));
            }
        }
        Chamber::Lair => {
            for s in [-1.0, 1.0] {
                let p = at(half.x - 0.4, s * half.y * 0.5, 0.0);
                out.push(("chest", p, facing(-1.0, 0.0)));
            }
        }
    }
    out
}
