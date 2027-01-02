//! What lies about in a place, once its furniture stands: plates and mugs
//! before the seats, candles, jugs and bottles down the middle of a table
//! and along a counter, rugs, and the beams its lamps hang from. All of it
//! is out of a body's way, so nothing here can shut a room.
use super::kit::{self, Kit, Thing};
use super::uses::{Look, Wanted};
use super::{inside, things};
use crate::cook::source_schemas::world::place::Purpose;
use glam::{DQuat, DVec2, DVec3, Vec3Swizzles};
use og_core::form::Form;
use og_core::hash;
use og_shape::generators::Mesh;
use og_shape::generators::{building as b, prop};
use std::collections::BTreeMap;

/// A thing of the kit where it lies.
pub(super) struct Laid {
    pub kind: usize,
    pub position: DVec3,
    pub yaw: f64,
}

/// Draws from a seed, one after another.
struct Draw(u64);

impl Draw {
    fn unit(&mut self) -> f64 {
        f64::from(hash::unit24_of64(hash::splitmix64_next(&mut self.0)))
    }

    fn within(&mut self, reach: f64) -> f64 {
        (self.unit() * 2.0 - 1.0) * reach
    }

    fn of<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[((self.unit() * all.len() as f64) as usize).min(all.len() - 1)]
    }
}

struct Table<'a> {
    kit: &'a Kit,
    draw: Draw,
    /// Where a thing's middle is and which way it faces.
    at: DVec3,
    yaw: f64,
    out: Vec<Laid>,
}

impl Table<'_> {
    /// Lays one of the things called `name` at `x`, `z` and `y` up from the
    /// thing's foot, turned anyhow.
    fn put(&mut self, name: &str, x: f64, y: f64, z: f64) {
        let unlike = self.kit.called(name).count() as f64;
        let nth = (self.draw.unit() * unlike) as usize;
        let kind = self
            .kit
            .called(name)
            .nth(nth)
            .expect("a thing of the kit")
            .0;
        let turn = DQuat::from_rotation_y(self.yaw);
        self.out.push(Laid {
            kind,
            position: self.at + turn * DVec3::new(x, y, z),
            yaw: self.yaw + self.draw.within(std::f64::consts::PI),
        });
    }

    /// Lays a row of `names` drawn by chance along `wide` metres.
    fn row(&mut self, names: &[&str], chance: f64, wide: f64, y: f64, z: f64) {
        /// Metres a thing in a row takes: the widest is a pot.
        const EACH: f64 = 0.34;
        let n = (wide / EACH) as usize;
        for i in 0..n {
            if self.draw.unit() < chance {
                let x = wide * ((i as f64 + 0.5) / n as f64 - 0.5) + self.draw.within(0.04);
                let name = self.draw.of(names);
                self.put(name, x, y, z);
            }
        }
    }
}

/// The highest place of `t` things are put on.
fn top(t: &Thing) -> Option<&prop::Spot> {
    (t.made.spots.iter())
        .filter(|s| s.kind == prop::Use::Put && s.on.is_none())
        .max_by(|a, b| a.position.y.total_cmp(&b.position.y))
}

/// What lies about in the rooms of `made`, as `density` has it.
pub(super) fn lay(density: f64, kit: &Kit, made: &b::Built, seed: u64) -> Vec<Laid> {
    let mut out = Vec::new();
    for (i, (p, thing)) in things(kit, made).enumerate() {
        let mut t = Table {
            kit,
            draw: Draw(seed << 20 ^ i as u64),
            at: p.position,
            yaw: p.yaw,
            out: Vec::new(),
        };
        let some = density;
        match (thing.name, top(thing)) {
            ("table" | "trestle", Some(s)) => {
                let (half, y) = (thing.made.size.xz() / 2.0, s.position.y);
                for seat in seats(kit, made, p, half) {
                    if t.draw.unit() < some {
                        let x = seat.x.clamp(0.2 - half.x, half.x - 0.2);
                        let z = seat.y.signum() * (half.y - 0.16);
                        let dish = t.draw.of(&["plate", "plate", "bowl"]);
                        t.put(dish, x, y, z);
                        // At the right hand, off the middle's things.
                        t.put("mug", x - seat.y.signum() * 0.21, y, z);
                    }
                }
                t.put("candlestick", 0.0, y, 0.0);
                for x in [-0.27, 0.27] {
                    if t.draw.unit() < some {
                        let name = t.draw.of(&["jug", "bottle"]);
                        t.put(name, x, y, 0.0);
                    }
                }
            }
            ("worktable", Some(s)) => {
                let names = ["pot", "bowl", "jug", "plate", "bottle"];
                t.row(&names, some, thing.made.size.x - 0.1, s.position.y, 0.0);
            }
            ("counter", Some(s)) => {
                let names = ["mug", "mug", "jug", "bottle", "candlestick"];
                // On the keeper's side of it.
                t.row(&names, some, thing.made.size.x - 0.2, s.position.y, -0.12);
            }
            ("cabinet" | "drawers", Some(s)) => {
                let names = ["candlestick", "jug", "bowl", "bottle"];
                t.row(
                    &names,
                    some * 0.6,
                    thing.made.size.x - 0.1,
                    s.position.y,
                    0.0,
                );
            }
            ("hearth" | "fireplace", Some(s)) if s.position.y > 0.9 => {
                let names = ["candlestick", "jug", "bottle", "mug"];
                t.row(&names, some * 0.7, s.size.x, s.position.y, s.position.z);
            }
            _ => {}
        }
        if matches!(thing.name, "hearth" | "fireplace" | "bed") {
            rug(&mut t, thing, p, made);
        }
        out.append(&mut t.out);
    }
    out
}

/// What stands before a building's front along a street: a sign where one
/// sells, a seat or what is sold by the wall, clear of the door's steps.
pub(super) fn front(w: &Wanted, kit: &Kit, made: &b::Built, seed: u64) -> Vec<Laid> {
    /// Metres off a door's middle its steps reach, and off the wall one stands.
    const DOOR: f64 = 1.3;
    const OFF: f64 = 0.08;
    let door = (made.doors.iter()).find(|d| d.rooms[1] == b::OUTSIDE);
    let Some(leaf) = door.and_then(|d| d.leaf.as_ref()) else {
        return Vec::new();
    };
    let half = DVec2::from(w.size) / 2.0;
    let turn = DQuat::from_rotation_y(leaf.yaw);
    let at = leaf.position.x + (turn * DVec3::X).x * leaf.width / 2.0;
    // The side of the door with the more wall.
    let more = if at > 0.0 { -1.0 } else { 1.0 };
    let mut t = Table {
        kit,
        draw: Draw(seed << 8 ^ 0x6672_6f6e),
        at: DVec3::new(0.0, 0.0, half.y),
        yaw: 0.0,
        out: Vec::new(),
    };
    let purpose = w.ground[0].0;
    // Rightwards from the building's corner, or leftwards from its other.
    let corner = |t: &mut Table<'_>, side: f64, names: &[&str]| {
        let mut x = half.x - 0.15;
        for name in names {
            let size = kit
                .called(name)
                .next()
                .expect("a thing of the kit")
                .1
                .made
                .size;
            x -= size.x / 2.0;
            if x - size.x / 2.0 < side * at + DOOR {
                break;
            }
            t.put(name, side * x, 0.0, size.z / 2.0 + OFF);
            if size.x > 1.0 {
                t.out.last_mut().expect("it").yaw = 0.0;
            }
            x -= size.x / 2.0 + 0.12;
        }
    };
    match purpose {
        Purpose::Taproom => {
            corner(&mut t, more, &["barrel", "seat"]);
            corner(&mut t, -more, &["barrel", "barrel"]);
        }
        Purpose::Shop => {
            corner(&mut t, more, &["crate", "crate", "sack", "basket"]);
            corner(&mut t, -more, &["barrel"]);
        }
        _ if t.draw.unit() < 0.5 => corner(&mut t, more, &["barrel", "seat"]),
        _ => corner(&mut t, more, &["barrel"]),
    }
    if matches!(purpose, Purpose::Taproom | Purpose::Shop) {
        let size = kit.called("sign").next().expect("a sign").1.made.size;
        // Beside what is over the door.
        let off = match w.look {
            Look { porch: true, .. } => 1.6,
            Look { canopy: true, .. } => 1.15,
            _ => 0.85,
        };
        t.put("sign", at + more * off, 2.5, size.x / 2.0);
        t.out.last_mut().expect("the sign").yaw = -std::f64::consts::FRAC_PI_2;
    }
    t.out
}

/// Where the seats drawn up to a table are, in its frame.
fn seats(kit: &Kit, made: &b::Built, table: &b::Piece, half: DVec2) -> Vec<DVec2> {
    let into = DQuat::from_rotation_y(-table.yaw);
    (things(kit, made))
        .filter(|(p, _)| p.storey == table.storey)
        .flat_map(|(p, t)| {
            let turn = DQuat::from_rotation_y(p.yaw);
            (t.uses.iter().filter(|u| u.does.r#use == "sit"))
                .map(move |u| p.position + turn * DVec3::new(u.at[0], 0.0, u.at[1]))
        })
        .map(|at| (into * (at - table.position)).xz())
        .filter(|q| q.x.abs() < half.x && q.y.abs() > half.y && q.y.abs() < half.y + 0.5)
        .collect()
}

/// Lays a rug before a hearth or beside a bed, where the floor is free of
/// stairs and it lies within the room.
fn rug(t: &mut Table<'_>, thing: &Thing, p: &b::Piece, made: &b::Built) {
    let (_, rug) = t.kit.called("rug").next().expect("a rug");
    let (half, own) = (rug.made.size / 2.0, thing.made.size / 2.0);
    let turn = DQuat::from_rotation_y(p.yaw);
    let before = [DVec3::new(0.0, 0.0, own.z + 0.3 + half.z)];
    let beside = [-1.0, 1.0].map(|s| DVec3::new(s * (own.x + 0.05 + half.x), 0.0, 0.2));
    let places = match thing.name {
        "hearth" | "fireplace" => &before[..],
        _ => &beside[..],
    };
    let Some(room) = (made.rooms.iter())
        .find(|r| r.storey == p.storey && inside(&r.polygon, p.position.xz(), 0.0))
    else {
        return;
    };
    let steps = (made.parts.iter().filter(|(label, _)| label == "stairs"))
        .flat_map(|(_, m)| {
            m.positions
                .iter()
                .map(|p| DVec3::from(glam::Vec3::from(*p)))
        })
        .filter(|q| q.y > p.position.y + 0.01 && q.y < p.position.y + 1.5);
    let steps: Vec<DVec3> = steps.collect();
    let free = |at: &&DVec3| {
        let corner = |x: f64, z: f64| {
            (p.position + turn * (**at + DVec3::new(x * half.x, 0.0, z * half.z))).xz()
        };
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .into_iter()
            .all(|(x, z)| inside(&room.polygon, corner(x, z), 0.1))
            && !steps.iter().any(|q| {
                let q = turn.inverse() * (*q - p.position) - **at;
                q.x.abs() < half.x + 0.05 && q.z.abs() < half.z + 0.05
            })
    };
    if let Some(at) = places.iter().find(free).copied() {
        t.put("rug", at.x, 0.002, at.z);
        t.out.last_mut().expect("the rug").yaw = p.yaw;
    }
}

/// The beams under each storey's ceilings, across each room, one over every
/// lamp that hangs there; none where the ceiling is open over the stairs.
pub(super) fn beams(w: &Wanted, kit: &Kit, made: &b::Built, form: Form) -> BTreeMap<u32, Mesh> {
    /// Metres between two, about, and across one.
    const APART: f64 = 1.5;
    const WIDE: f64 = 0.14;
    const STEP: f64 = 0.1;
    let deep = w.beams();
    let ceilings: Vec<[DVec3; 3]> = (made.parts.iter())
        .filter(|(label, _)| label == "ceiling")
        .flat_map(|(_, m)| {
            let at = |i: u32| DVec3::from(glam::Vec3::from(m.positions[i as usize]));
            (m.indices.as_chunks::<3>().0.iter()).map(move |t| t.map(at))
        })
        .collect();
    let covered = |p: DVec3| {
        ceilings.iter().any(|t| {
            let side = |i: usize| (t[(i + 1) % 3] - t[i]).xz().perp_dot((p - t[i]).xz());
            let s = [side(0), side(1), side(2)];
            (t[0].y - p.y).abs() < 0.02
                && (s.iter().all(|v| *v >= -1e-9) || s.iter().all(|v| *v <= 1e-9))
        })
    };
    let mut out: BTreeMap<u32, Mesh> = BTreeMap::new();
    for r in &made.rooms {
        let (lo, hi) = (r.polygon.iter()).fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |a, p| {
            (a.0.min(*p), a.1.max(*p))
        });
        let over = (ceilings.iter().map(|t| t[0].y)).filter(|y| *y > r.floor + 1.0);
        let Some(ceiling) = over.min_by(f64::total_cmp) else {
            continue;
        };
        let lamps: Vec<DVec2> = (things(kit, made))
            .filter(|(p, t)| p.storey == r.storey && matches!(t.name, "chandelier" | "pendant"))
            .map(|(p, _)| p.position.xz())
            .filter(|p| inside(&r.polygon, *p, 0.0))
            .collect();
        // Side by side along the room's longer way.
        let size = hi - lo;
        let k = usize::from(size.y > size.x);
        let (first, apart) = match lamps[..] {
            [a, b, ..] if (a[k] - b[k]).abs() > 0.1 => (a[k], (a[k] - b[k]).abs()),
            [a, ..] => (a[k], size[k]),
            [] => ((lo[k] + hi[k]) / 2.0, size[k]),
        };
        // An odd number to a lamp, so that one is over each.
        let apart = apart / (2.0 * (apart / APART / 2.0).floor() + 1.0);
        let back = ((first - lo[k] - WIDE) / apart).floor();
        let mut s = first - back * apart;
        while s < hi[k] - WIDE {
            let at = |c: f64| {
                let p = if k == 0 {
                    DVec2::new(s, c)
                } else {
                    DVec2::new(c, s)
                };
                DVec3::new(p.x, ceiling, p.y)
            };
            let steps = (size[1 - k] / STEP) as usize;
            let c = |i: usize| lo[1 - k] + size[1 - k] * i as f64 / steps as f64;
            let clear = |i: usize| covered(at(c(i).clamp(lo[1 - k] + 0.02, hi[1 - k] - 0.02)));
            let mut from = None;
            for i in 0..=steps + 1 {
                match (from, i <= steps && clear(i)) {
                    (None, true) => from = Some(i),
                    (Some(a), false) => {
                        from = None;
                        let (a, b) = (at(c(a)), at(c(i - 1)));
                        if a.distance(b) > 0.6 {
                            let half = if k == 0 {
                                DVec3::new(WIDE / 2.0, deep / 2.0, a.distance(b) / 2.0)
                            } else {
                                DVec3::new(a.distance(b) / 2.0, deep / 2.0, WIDE / 2.0)
                            };
                            let middle = (a + b) / 2.0 - DVec3::Y * (deep / 2.0);
                            let beams: &mut Mesh = out.entry(r.storey).or_default();
                            if form.is_life() {
                                kit::cuboid(beams, middle, half);
                            } else {
                                b::timber(beams, middle, half, form);
                            }
                        }
                    }
                    _ => {}
                }
            }
            s += apart;
        }
    }
    out
}
