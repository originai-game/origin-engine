//! What hangs outside a district's buildings: signs and awnings on its shop
//! fronts, shutters and flowers at the windows above, gutters and the pipes
//! under them, a lamp and a letter box at a street door, washing across an
//! alley. Each is an og.procgen.prop hung by its `wall` spot where
//! og-shape's `Built::outward` and `Built::walls` say, and only where it
//! covers no other opening, cuts through nothing hung before it, no wall of
//! any building and no doorway. A wall with a building close before its
//! openings stays bare, but for washing.
//!
//! A building draws one make and one of [`UNLIKE`] seeds for all it has, not
//! its neighbour's, and what is near ([`give`]) a size already made is
//! stretched from it, so the unlike models are few. A scene's copies of one
//! are one og.CoverModel over its instance set: a town hangs thousands, and an
//! entity each would cost the frame more than the buildings do. Only a lamp's
//! light is an entity.
use std::collections::BTreeMap;

use glam::{DQuat, DVec2, DVec3, Vec3Swizzles as _};
use og_api::wire::PropDesc;
use og_render_data::instances::{Instance, InstanceSet};
use og_shape::generators::building::{self as b, OutwardUse};
use og_shape::generators::layout::{Lot, Poly};
use og_shape::generators::prop::{self, Made};
use serde_json::{Value, json};

use super::build::Draw;
use crate::cook::source_schemas::desc::Desc;
use crate::cook::source_schemas::world::district as input;
use crate::cook::source_schemas::world::scene::EntityInput;

/// Seeds a kind of one make and size is made with.
const UNLIKE: u32 = 2;
/// How far a size may be from a model's of `kind` for it to be stretched to
/// it: what is long and plain shows it least. An unlike model costs a frame
/// far more than another copy of one.
fn give(kind: &str) -> f64 {
    match kind {
        "gutter" => 0.5,
        "downpipe" | "clothesline" | "fascia" => 0.4,
        _ => 0.3,
    }
}
/// What an awning leaves free over the pavement (m).
const HEADROOM: f64 = 2.2;
/// A lamp beside a door shows the door, not the street: its share of the light
/// its kind gives a room.
const DIM: f64 = 0.3;
/// And of how far it reaches.
const REACH: f64 = 0.7;
/// How near the camera a lamp lights the wall (m); farther ones only glow.
const NEAR: f64 = 25.0;
/// The narrowest and the widest gap a washing line crosses (m).
const ALLEY: [f64; 2] = [1.8, 7.0];

/// The share of its places each kind hangs at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shares {
    makes: Vec<Value>,
    fascia: f64,
    awning: f64,
    shutters: f64,
    window_box: f64,
    gutter: f64,
    wall_lamp: f64,
    letterbox: f64,
    clothesline: f64,
}

impl Shares {
    /// None: nothing hangs.
    pub fn of(f: Option<input::Fittings>) -> Option<Shares> {
        let own = match f {
            Some(input::Fittings::Hung(false)) => return None,
            Some(input::Fittings::Shares(s)) => Some(s),
            Some(input::Fittings::Hung(true)) | None => None,
        };
        let share = |of: fn(&input::FittingShares) -> Option<f64>, usual: f64| {
            own.as_ref().and_then(of).unwrap_or(usual)
        };
        let makes = own.as_ref().and_then(|s| s.makes.clone());
        Some(Shares {
            makes: makes.map_or_else(
                || vec![json!("country"), json!("classic")],
                |m| {
                    m.iter()
                        .map(|m| json!(format!("{m:?}").to_lowercase()))
                        .collect()
                },
            ),
            fascia: share(|s| s.fascia, 0.85),
            awning: share(|s| s.awning, 0.7),
            shutters: share(|s| s.shutters, 0.45),
            window_box: share(|s| s.window_box, 0.25),
            gutter: share(|s| s.gutter, 1.0),
            wall_lamp: share(|s| s.wall_lamp, 0.5),
            letterbox: share(|s| s.letterbox, 0.6),
            clothesline: share(|s| s.clothesline, 0.5),
        })
    }
}

/// A model of a size it is stretched to: its place in [`Fitter::models`], its
/// parts there and how much it is stretched.
struct Model {
    index: usize,
    size: DVec3,
    stretch: DVec3,
}

/// A model made: its kind, what it was asked for besides its size, its id, its
/// input, itself and whether the wind moves it.
pub(super) struct Kind {
    kind: &'static str,
    like: String,
    pub id: String,
    pub input: Value,
    made: Made,
    sways: bool,
}

/// What hangs in one cell.
#[derive(Default)]
pub(super) struct Hung {
    copies: Vec<(usize, DVec3, f64, DVec3)>,
    lamps: Vec<(usize, DVec3, f64, DVec3)>,
}

/// A rectangle on a wall that something covers: the middle of its foot, the
/// wall's yaw, half its width and its height.
#[derive(Clone, Copy)]
struct Patch {
    foot: DVec3,
    yaw: f64,
    half: f64,
    tall: f64,
}

impl Patch {
    fn meets(&self, o: &Patch) -> bool {
        /// What may touch.
        const HAIR: f64 = 0.004;
        let d = o.foot - self.foot;
        out(self.yaw).dot(out(o.yaw)) > 0.98
            && d.dot(out(self.yaw)).abs() < 0.5
            && d.dot(along(self.yaw)).abs() < self.half + o.half - HAIR
            && d.y < self.tall - HAIR
            && -d.y < o.tall - HAIR
    }
}

/// How deep one thing may be in another and still only touch it (m).
const HAIR: f64 = 0.01;

/// The room something takes up.
struct Bulk {
    kind: &'static str,
    middle: DVec3,
    yaw: f64,
    half: DVec3,
}

impl Bulk {
    /// What stands `deep` before a wall from `foot`, the middle of its bottom.
    fn before(foot: DVec3, yaw: f64, wide: f64, tall: f64, deep: f64) -> Bulk {
        Bulk {
            kind: "",
            middle: foot + DVec3::Y * (tall / 2.0) + out(yaw) * (deep / 2.0),
            yaw,
            half: DVec3::new(wide, tall, deep) / 2.0,
        }
    }

    fn cuts(&self, o: &Bulk) -> bool {
        // A pipe hangs from its gutter's outlet.
        if [self.kind, o.kind]
            .iter()
            .all(|k| ["gutter", "downpipe"].contains(k))
            && self.kind != o.kind
        {
            return false;
        }
        let d = o.middle - self.middle;
        let reach = |b: &Bulk, axis: DVec3| {
            along(b.yaw).dot(axis).abs() * b.half.x + out(b.yaw).dot(axis).abs() * b.half.z
        };
        d.y.abs() < self.half.y + o.half.y - HAIR
            && [along(self.yaw), out(self.yaw), along(o.yaw), out(o.yaw)]
                .into_iter()
                .all(|a| d.dot(a).abs() < reach(self, a) + reach(o, a) - HAIR)
    }
}

/// A storey of a building, its walls and what is between them.
struct Solid {
    outline: Poly,
    middle: DVec2,
    radius: f64,
    from: f64,
    to: f64,
}

impl Solid {
    fn new(outline: Vec<DVec2>, from: f64, to: f64) -> Solid {
        let middle = outline.iter().sum::<DVec2>() / outline.len() as f64;
        let radius = (outline.iter()).fold(0.0, |r, p| p.distance(middle).max(r));
        Solid {
            outline: Poly::new(outline, None),
            middle,
            radius,
            from,
            to,
        }
    }

    fn cut_by(&self, b: &Bulk) -> bool {
        let at = b.middle.xz();
        if b.middle.y + b.half.y - HAIR <= self.from
            || b.middle.y - b.half.y + HAIR >= self.to
            || at.distance(self.middle) > self.radius + b.half.xz().length()
        {
            return false;
        }
        let sides = [(along(b.yaw), b.half.x), (out(b.yaw), b.half.z)];
        let inside = (sides.iter().flat_map(|&(a, h)| [(a.xz(), h), (-a.xz(), h)]))
            .fold(self.outline.clone(), |p, (a, h)| {
                p.clip(a, at.dot(a) + h - HAIR, None)
            });
        inside.len() > 2 && inside.area().abs() > 1e-6
    }
}

/// A building as [`Fitter`] hangs things on it.
struct House<'a> {
    desc: b::Building,
    /// Its outer openings, its outer walls and its floor's height alone.
    made: b::Built,
    lot: &'a Lot,
    cell: (i64, i64),
}

fn out(yaw: f64) -> DVec3 {
    DQuat::from_rotation_y(yaw) * DVec3::Z
}

/// Left to right, seen from outside.
fn along(yaw: f64) -> DVec3 {
    DQuat::from_rotation_y(yaw) * DVec3::X
}

/// A storey's wall, for a line to be tied to.
struct Side {
    block: usize,
    cell: (i64, i64),
    wall: b::OuterWall,
    style: (Value, u32),
}

pub(super) struct Fitter<'a> {
    shares: &'a Shares,
    rel: &'a str,
    pub models: Vec<Kind>,
    /// What hangs, by cell: where in the district.
    pub hung: BTreeMap<(i64, i64), Hung>,
    /// What covers the walls of the building at hand, and of all before it.
    taken: Vec<Patch>,
    ties: Vec<Patch>,
    /// All that hangs.
    bulks: Vec<Bulk>,
    houses: Vec<House<'a>>,
    /// The houses, storey by storey.
    solids: Vec<Solid>,
    /// What a leaf may sweep before each outer door.
    doorways: Vec<Bulk>,
    sides: Vec<Side>,
    /// The last building's street, make and seed.
    last: Option<(usize, usize, u32)>,
    seed: u64,
}

fn round(v: f64, step: f64) -> f64 {
    (v / step).round() * step
}

impl<'a> Fitter<'a> {
    pub fn new(shares: &'a Shares, rel: &'a str) -> Self {
        Fitter {
            shares,
            rel,
            models: Vec::new(),
            hung: BTreeMap::new(),
            taken: Vec::new(),
            ties: Vec::new(),
            bulks: Vec::new(),
            houses: Vec::new(),
            solids: Vec::new(),
            doorways: Vec::new(),
            sides: Vec::new(),
            last: None,
            seed: 0,
        }
    }

    /// The model of `kind` in `style`, `size` (0: its own) and with `more`.
    fn model(
        &mut self,
        kind: &'static str,
        style: &(Value, u32),
        size: DVec3,
        more: &[(&str, Value)],
    ) -> Result<Model, String> {
        let mut desc = json!({
            "kind": kind, "make": style.0, "seed": style.1 * 7 + 3, "wear": 0.25,
        });
        for (key, value) in more {
            desc[key] = value.clone();
        }
        let like = desc.to_string();
        let ratio = |m: &Made| {
            let of = |a: f64, b: f64| if a > 0.0 { a / b } else { 1.0 };
            DVec3::new(
                of(size.x, m.size.x),
                of(size.y, m.size.y),
                of(size.z, m.size.z),
            )
        };
        let near = |r: DVec3| (r - DVec3::ONE).abs().max_element();
        let best = (self.models.iter().enumerate())
            .filter(|(_, k)| k.like == like)
            .map(|(i, k)| (i, near(ratio(&k.made))))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let index = match best {
            Some((i, far)) if far <= give(kind) => i,
            _ => {
                let mm = |v: f64| (v * 1000.0).round() / 1000.0;
                desc["size"] = json!({"x": mm(size.x), "y": mm(size.y), "z": mm(size.z)});
                let d: Desc<PropDesc> =
                    serde_json::from_value(desc.clone()).map_err(|e| e.to_string())?;
                let made = prop::prop(&og_generation::prop_desc(d.0))
                    .map_err(|e| format!("its {kind}: {e}"))?;
                // Its light is an entity's own.
                desc["lights"] = json!(false);
                desc["joined"] = json!(true);
                self.models.push(Kind {
                    kind,
                    like,
                    id: format!("{}#fitting-{}", self.rel, self.models.len()),
                    input: json!({ "kind": "geometry", "desc": { "items": [
                        { "name": kind, "input": { "kind": "prop", "desc": desc } },
                    ] } }),
                    sways: made.line.is_some(),
                    made,
                });
                self.models.len() - 1
            }
        };
        let made = &self.models[index].made;
        let stretch = ratio(made);
        Ok(Model {
            index,
            size: made.size * stretch,
            stretch,
        })
    }

    /// Where `model`'s spot `name` is.
    fn spot(&self, model: &Model, name: &str) -> DVec3 {
        let spots = &self.models[model.index].made.spots;
        (spots.iter().find(|s| s.name == name)).map_or(DVec3::ZERO, |s| s.position * model.stretch)
    }

    /// Hangs `model` with its origin at `at`, unless it would cut through what
    /// hangs already, a building or a doorway.
    fn hang(&mut self, cell: (i64, i64), model: &Model, at: DVec3, yaw: f64) -> bool {
        let bulk = Bulk {
            kind: self.models[model.index].kind,
            middle: at + DVec3::Y * (model.size.y / 2.0),
            yaw,
            half: model.size / 2.0,
        };
        if (self.bulks.iter().chain(&self.doorways)).any(|b| b.cuts(&bulk))
            || self.solids.iter().any(|s| s.cut_by(&bulk))
        {
            return false;
        }
        self.bulks.push(bulk);
        let hung = self.hung.entry(cell).or_default();
        let copy = (model.index, at, yaw, model.stretch);
        hung.copies.push(copy);
        if !self.models[model.index].made.lamps.is_empty() {
            hung.lamps.push(copy);
        }
        true
    }

    /// The entities that draw and light what hangs in a cell whose middle is
    /// `origin`, its scene `scene`, and the instance set they draw.
    pub fn entities(
        &self,
        hung: &Hung,
        scene: &str,
        origin: DVec3,
    ) -> Result<(Vec<EntityInput>, InstanceSet), String> {
        let copies = (hung.copies.iter())
            .map(|&(model, at, yaw, stretch)| {
                let turn = DQuat::from_rotation_y(yaw).as_quat();
                let at = (at - origin).as_vec3();
                Instance::new(at, turn, stretch.as_vec3(), model as u16, 0)
            })
            .collect();
        let set = InstanceSet::new([0.0; 3], copies);
        let of = json!({"$ogRef": format!("{scene}#{}", crate::cook::scene::INSTANCES)});
        let mut out = Vec::new();
        for (k, m) in self.models.iter().enumerate() {
            if !hung.copies.iter().any(|c| c.0 == k) {
                continue;
            }
            out.push(
                json!({"name": format!("{scene}/fitting-{k}"), "components": {
                    "og.Transform": {"position": [0, 0, 0]},
                    // Flat on a wall, all but an awning bounce what it does.
                    "og.GroundCover": {
                        "instances": of, "kind": k, "colorVariation": 0,
                        "globalIllumination": m.kind == "awning",
                    },
                    "og.CoverModel": {
                        "model": {"$ogRef": m.id}, "sway": if m.sways { 1.0 } else { 0.0 },
                    },
                }}),
            );
        }
        for (n, &(model, at, yaw, stretch)) in hung.lamps.iter().enumerate() {
            let made = &self.models[model].made;
            let lights = crate::cook::model_text::prop_lights(made);
            for (i, l) in lights.iter().enumerate() {
                let mut p = l.position * stretch;
                // One light for a row of lamps stands off as far as shows the
                // row evenly.
                if made.lamps.len() > lights.len() {
                    p.z += made.size.x * stretch.x * 0.3;
                }
                let p = at - origin + DQuat::from_rotation_y(yaw) * p;
                out.push(json!({
                    "name": format!("{scene}/lamp-{n}-{i}"),
                    "components": {
                        "og.Transform": {"position": p.to_array().map(|v| (v * 1e4).round() / 1e4)},
                        "og.PointLight": {
                            "color": l.color.to_array(), "intensity": l.intensity * DIM,
                            "distance": l.range * REACH, "radius": 0.04,
                            "drawDistance": NEAR, "nightOnly": true,
                        },
                    },
                }));
            }
        }
        let out: Result<Vec<EntityInput>, _> =
            out.into_iter().map(serde_json::from_value).collect();
        Ok((out.map_err(|e| e.to_string())?, set))
    }

    /// Whether nothing covers `p` but what is in `but`; it is covered then.
    fn take(&mut self, p: Patch, but: &[usize]) -> bool {
        let free = (self.taken.iter().enumerate()).all(|(i, t)| but.contains(&i) || !p.meets(t));
        if free {
            self.taken.push(p);
        }
        free
    }

    /// Takes what stands on `lot`: `made`, built from `desc`.
    pub fn stand(&mut self, desc: b::Building, made: b::Built, lot: &'a Lot, cell: (i64, i64)) {
        let ridge = (made.parts.iter().flat_map(|(_, m)| &m.positions))
            .fold(made.top, |y, p| y.max(p[1].into()));
        let last = made.walls.last().map_or(0, |w| w.storey);
        for storey in made.walls.chunk_by(|a, b| a.storey == b.storey) {
            let to = if storey[0].storey == last {
                ridge
            } else {
                storey[0].top
            };
            let outline = storey.iter().map(|w| w.from.xz()).collect();
            self.solids.push(Solid::new(outline, storey[0].from.y, to));
        }
        // A ruin's walls are not listed.
        if made.walls.is_empty() {
            let outline = desc.footprint.clone();
            self.solids.push(Solid::new(outline, made.floor, ridge));
        }
        for o in made.outward.iter().filter(|o| o.r#use == OutwardUse::Door) {
            let sweep = Bulk::before(o.position, o.yaw, o.width, o.height, o.width);
            self.doorways.push(sweep);
        }
        self.houses.push(House {
            desc,
            made: b::Built {
                outward: made.outward,
                walls: made.walls,
                floor: made.floor,
                ..Default::default()
            },
            lot,
            cell,
        });
    }

    /// Hangs all of it. `ground` is the pavement's height.
    pub fn hang_all(&mut self, ground: &dyn Fn(DVec2) -> f64) -> Result<(), String> {
        for h in std::mem::take(&mut self.houses) {
            // An opening with less before it than what hangs at it is wide (a
            // window's leaves lie open over twice its width) has no room for
            // it to be opened or seen: its wall stays bare. Only washing
            // still crosses to it.
            let bare: Vec<u32> = (h.made.outward.iter())
                .filter(|o| {
                    let foot = o.position + out(o.yaw) * (2.0 * HAIR);
                    let deep = match o.r#use {
                        OutwardUse::Window => 2.0 * o.width,
                        _ => o.width,
                    };
                    let room = Bulk::before(foot, o.yaw, o.width, o.height, deep);
                    self.solids.iter().any(|s| s.cut_by(&room))
                })
                .map(|o| o.wall)
                .collect();
            self.building(&h, &bare, ground)?;
        }
        self.lines()
    }

    fn building(
        &mut self,
        House {
            desc,
            made,
            lot,
            cell,
        }: &House<'_>,
        bare: &[u32],
        ground: &dyn Fn(DVec2) -> f64,
    ) -> Result<(), String> {
        let cell = *cell;
        let s = self.shares.clone();
        self.seed = lot.seed;
        let mut draw = Draw::new(lot.seed, "fittings");
        let mut make = (draw.unit() * s.makes.len() as f64) as usize;
        let mut seed = (draw.unit() * f64::from(UNLIKE)) as u32;
        // Not as next door.
        if self.last == Some((lot.street, make, seed)) {
            seed = (seed + 1) % UNLIKE;
            make = (make + 1) % s.makes.len();
        }
        self.last = Some((lot.street, make, seed));
        let style = (s.makes[make].clone(), seed);

        // Walls laid of stones stand proud of their line.
        let proud = (desc.stonework.as_ref()).map_or(0.0, |w| w.laid.relief + 0.01);
        self.taken.clear();
        let trim = |o: &b::Outward| desc.openings[o.opening as usize].dressing.as_ref();
        let under = |o: &b::Outward| {
            trim(o)
                .and_then(|d| d.sill.as_ref())
                .map_or(0.0, |t| t.height)
        };
        let over = |o: &b::Outward| {
            trim(o).map_or(0.0, |d| {
                [&d.lintel, &d.canopy]
                    .into_iter()
                    .flatten()
                    .map(|t| t.height)
                    .sum()
            })
        };
        for o in &made.outward {
            self.taken.push(Patch {
                foot: o.position - DVec3::Y * under(o),
                yaw: o.yaw,
                half: o.width / 2.0,
                tall: o.height + under(o) + over(o),
            });
        }
        let to_street = |yaw: f64| desc.facing(out(yaw).xz()) == Some(b::Sides::Front);
        let of = |u: OutwardUse| {
            (made.outward.iter().enumerate())
                .filter(move |(_, o)| o.r#use == u && !bare.contains(&o.wall))
        };

        // Shop fronts.
        let (sign, shade) = (draw.unit() < s.fascia, draw.unit() < s.awning);
        let shops: Vec<(usize, &b::Outward)> = of(OutwardUse::Shop)
            .filter(|(_, o)| to_street(o.yaw))
            .collect();
        // What hangs over an opening goes no farther than its wall does.
        let ends = |o: &b::Outward| {
            let w = &made.walls[o.wall as usize];
            [w.from, w.to].map(|p| (p - o.position).dot(along(o.yaw)))
        };
        for &(i, o) in &shops {
            let top = o.position.y + o.height + over(o);
            let covered = trim(o).is_some_and(|d| d.canopy.is_some());
            let low = ground(DVec2::new(o.position.x, o.position.z)) + HEADROOM + 0.02;
            let head = if over(o) > 0.0 { top - 0.03 } else { top + 0.1 };
            let tall = (head - low).min(0.9);
            if !shade || covered || tall < 0.35 {
                continue;
            }
            let [left, right] = ends(o);
            let wide = (o.width + 0.3).min(2.0 * right.min(-left));
            let size = DVec3::new(wide, round(tall - 0.024, 0.05), 1.05);
            let foot = o.position.with_y(head - size.y) + out(o.yaw) * (proud + 0.06);
            let p = Patch {
                foot,
                yaw: o.yaw,
                half: size.x / 2.0,
                tall: size.y,
            };
            if self.take(p, &[i]) {
                let m = self.model("awning", &style, size, &[])?;
                self.hang(cell, &m, foot + out(o.yaw) * (size.z / 2.0), o.yaw);
            }
        }
        for shops in shops.chunk_by(|a, b| a.1.wall == b.1.wall).filter(|_| sign) {
            // One board over all of a wall's.
            let first = shops[0].1;
            let front = first.yaw;
            let at = |o: &b::Outward| (o.position - first.position).dot(along(front));
            let left = (shops.iter()).fold(f64::INFINITY, |a, (_, o)| a.min(at(o) - o.width / 2.0));
            let right =
                (shops.iter()).fold(-f64::INFINITY, |a, (_, o)| a.max(at(o) + o.width / 2.0));
            let [from, to] = ends(first);
            let (left, right) = ((left - 0.15).max(from), (right + 0.15).min(to));
            let foot = (shops.iter())
                .map(|(_, o)| o.position.y + o.height + over(o))
                .fold(0.0, f64::max)
                + 0.02;
            // Up to the first band or window over it.
            let up = desc.storeys[0].height + made.floor;
            let bands = (desc.courses.iter())
                .filter(|c| c.from <= 1 && c.to >= 1)
                .map(|c| up + c.bottom)
                .chain(
                    (desc.courses.iter())
                        .filter(|c| c.from == 0)
                        .map(|c| made.floor + c.bottom),
                )
                .filter(|y| *y > foot);
            let windows = (made.outward.iter())
                .filter(|o| o.storey == 1)
                .map(|o| o.position.y - under(o) - 0.4);
            let room = bands.chain(windows).fold(made.walls[0].top + 0.5, f64::min) - foot;
            let tall = round(room.min(0.62) - 0.03, 0.05);
            if tall >= 0.25 {
                let size = DVec3::new(right - left, tall, 0.16);
                let p = Patch {
                    foot: first.position.with_y(foot)
                        + along(front) * ((left + right) / 2.0)
                        + out(front) * (proud + 0.052),
                    yaw: front,
                    half: size.x / 2.0,
                    tall: size.y,
                };
                if self.take(p, &[]) {
                    let m = self.model("fascia", &style, size, &[])?;
                    self.hang(cell, &m, p.foot + out(front) * (size.z / 2.0), front);
                }
            }
        }

        // A street door's lamp and letter box, either side of it.
        for (_, o) in of(OutwardUse::Door).filter(|(_, o)| o.storey == 0 && to_street(o.yaw)) {
            for (kind, share, up, more) in [
                ("wallLamp", s.wall_lamp, 1.8, 0.24),
                ("letterbox", s.letterbox, 1.1, 0.3),
            ] {
                if draw.unit() >= share {
                    continue;
                }
                let m = self.model(kind, &style, DVec3::ZERO, &[])?;
                let first = if draw.unit() < 0.5 { -1.0 } else { 1.0 };
                for side in [first, -first] {
                    let p = Patch {
                        foot: o.position
                            + along(o.yaw) * (side * (o.width / 2.0 + more))
                            + DVec3::Y * up
                            + out(o.yaw) * proud,
                        yaw: o.yaw,
                        half: m.size.x / 2.0,
                        tall: m.size.y,
                    };
                    if self.within(made, &p) && self.take(p, &[]) {
                        self.hang(cell, &m, p.foot + out(o.yaw) * (m.size.z / 2.0), o.yaw);
                        break;
                    }
                }
            }
        }

        // Rain: a gutter along each eave to the street and to the yard, and
        // a pipe from its outlet to the ground.
        let last = desc.storeys.len() as u32 - 1;
        let stepped = desc.storeys.iter().any(|s| s.inset > 0.0);
        if draw.unit() < s.gutter && !stepped {
            for (i, w) in made.walls.iter().enumerate() {
                if w.storey != last || bare.contains(&(i as u32)) {
                    continue;
                }
                let rains = |w: &b::OuterWall| {
                    let to = desc.facing(out(w.yaw).xz());
                    w.eave.filter(|_| {
                        w.storey == last && matches!(to, Some(b::Sides::Front | b::Sides::Back))
                    })
                };
                let Some(eave) = rains(w) else {
                    continue;
                };
                // Round a corner the next one goes on where it ends.
                let on = |p: DVec3| {
                    let next = (made.walls.iter()).find(|o| {
                        rains(o).is_some()
                            && o.yaw != w.yaw
                            && [o.from, o.to].iter().any(|q| q.distance(p) < 0.01)
                    });
                    next.map_or(0.0, |o| {
                        let cos = out(o.yaw).dot(out(w.yaw));
                        eave.out * ((1.0 - cos) / (1.0 + cos).max(0.1)).sqrt()
                    })
                };
                let past = [on(w.from), on(w.to)];
                self.rain(w, past, &style, cell, proud, ground)?;
            }
        }

        // The windows above.
        let shut = draw.unit() < s.shutters;
        for (i, o) in of(OutwardUse::Window).filter(|(_, o)| o.storey > 0) {
            let flowers = draw.unit() < s.window_box;
            let wide = o.width / 4.0;
            let leaves = [-1.0, 1.0].map(|side| Patch {
                foot: o.position + along(o.yaw) * (side * (o.width / 2.0 + wide)),
                yaw: o.yaw,
                half: wide,
                tall: o.height,
            });
            if shut
                && desc.openings[o.opening as usize].rise == 0.0
                && leaves.iter().all(|p| self.within(made, p))
                && self.take(leaves[0], &[i])
            {
                if self.take(leaves[1], &[i]) {
                    let size = DVec3::new(o.width, o.height, 0.05);
                    let m = self.model("shutters", &style, size, &[("open", json!(1))])?;
                    let at = o.position + out(o.yaw) * (proud + size.z / 2.0);
                    self.hang(cell, &m, at, o.yaw);
                } else {
                    self.taken.pop();
                }
            }
            if flowers {
                // Before the sill, as high as it.
                let stands = trim(o)
                    .and_then(|d| d.sill.as_ref())
                    .map_or(0.0, |t| t.projection);
                let size = DVec3::new(o.width, 0.19, 0.22 + stands);
                let p = Patch {
                    foot: o.position - DVec3::Y * (size.y + 0.13),
                    yaw: o.yaw,
                    half: size.x / 2.0,
                    tall: size.y + 0.13,
                };
                if self.take(p, &[i]) {
                    let m = self.model("windowBox", &style, size, &[("filled", json!(0.8))])?;
                    let at = o.position - DVec3::Y * size.y + out(o.yaw) * (proud + size.z / 2.0);
                    self.hang(cell, &m, at, o.yaw);
                }
            }
        }

        // Where lines may be tied: the first floor's walls.
        for w in made.walls.iter().filter(|w| w.storey == 1.min(last)) {
            let block = lot.block;
            self.sides.push(Side {
                block,
                cell,
                wall: w.clone(),
                style: style.clone(),
            });
        }
        self.ties.append(&mut self.taken);
        Ok(())
    }

    /// Whether `p` is on one of the building's walls, not past its corner.
    fn within(&self, made: &b::Built, p: &Patch) -> bool {
        made.walls.iter().any(|w| {
            let d = p.foot - w.from;
            let s = d.dot(along(w.yaw));
            out(w.yaw).dot(out(p.yaw)) > 0.98
                && d.dot(out(w.yaw)).abs() < 0.3
                && (-0.01..w.top - w.from.y).contains(&d.y)
                && s - p.half > -0.004
                && s + p.half < w.from.distance(w.to) + 0.004
        })
    }

    /// The gutter under `w`'s eave, `past` its ends so far, and its pipe.
    fn rain(
        &mut self,
        w: &b::OuterWall,
        past: [f64; 2],
        style: &(Value, u32),
        cell: (i64, i64),
        proud: f64,
        ground: &dyn Fn(DVec2) -> f64,
    ) -> Result<(), String> {
        let Some(eave) = &w.eave else {
            return Ok(());
        };
        let long = w.from.distance(w.to);
        let size = DVec3::new(long + past[0] + past[1], 0.15, 0.13);
        let gutter = self.model("gutter", style, size, &[])?;
        let (e, n) = (along(w.yaw), out(w.yaw));
        let mid = (w.from + w.to) / 2.0 + e * ((past[1] - past[0]) / 2.0);
        let at = mid.with_y(eave.height + eave.depth - size.y - 0.01)
            + n * (eave.out + size.z / 2.0 + 0.003);
        let outlet = self.spot(&gutter, "outlet");
        if !self.hang(cell, &gutter, at, w.yaw) {
            return Ok(());
        }

        // At a corner the outlet is past the wall's end, the pipe just short.
        let end = (w.to - at).dot(e) - 0.12;
        if outlet.x > end + 0.15 {
            return Ok(());
        }
        let head = at + e * outlet.x.min(end) + DVec3::Y * outlet.y;
        let foot = ground(DVec2::new(head.x, head.z));
        // Its foot stops a little short of the ground or on it.
        let tall = ((head.y + 0.03 - foot) * 4.0).floor() / 4.0;
        if tall < 1.0 {
            return Ok(());
        }
        // As deep as sets its inlet under the outlet.
        let reach = eave.out + size.z / 2.0 - proud;
        let mut pipe = self.model("downpipe", style, DVec3::new(0.2, tall, reach + 0.1), &[])?;
        for _ in 0..2 {
            let inlet = self.spot(&pipe, "inlet").z + pipe.size.z / 2.0;
            let deep = pipe.size.z + reach - inlet;
            pipe = self.model("downpipe", style, DVec3::new(0.2, tall, deep), &[])?;
        }
        let back = head.with_y(head.y + 0.03 - tall) - n * (eave.out + size.z / 2.0 - proud);
        let p = Patch {
            foot: back,
            yaw: w.yaw,
            half: 0.12,
            tall: tall - 0.4,
        };
        if self.take(p, &[]) {
            self.hang(cell, &pipe, back + n * (pipe.size.z / 2.0), w.yaw);
        }
        Ok(())
    }

    /// Washing lines between walls that face each other over an alley or a
    /// yard: both on one block, whose ground is convex and has no street.
    fn lines(&mut self) -> Result<(), String> {
        let sides = std::mem::take(&mut self.sides);
        self.taken = std::mem::take(&mut self.ties);
        for (i, a) in sides.iter().enumerate() {
            let (e, n) = (along(a.wall.yaw), out(a.wall.yaw));
            let mut draw = Draw::new(self.seed ^ i as u64, "line");
            let share = draw.unit();
            for c in sides[i + 1..].iter().filter(|c| c.block == a.block) {
                if out(c.wall.yaw).dot(n) > -0.995 {
                    continue;
                }
                let gap = (c.wall.from - a.wall.from).dot(n);
                let of = |p: DVec3| (p - a.wall.from).dot(e);
                let (from, to) = (
                    of(c.wall.to).max(0.0) + 0.5,
                    of(c.wall.from).min(a.wall.from.distance(a.wall.to)) - 0.5,
                );
                let low = a.wall.from.y.max(c.wall.from.y);
                let high = low + 1.7;
                if !(ALLEY[0]..=ALLEY[1]).contains(&gap)
                    || to - from < 0.2
                    || high > a.wall.top.min(c.wall.top) - 0.2
                    || share >= self.shares.clothesline
                {
                    continue;
                }
                let size = DVec3::new(gap, 1.15, 0.1);
                let line = self.model("clothesline", &a.style, size, &[("filled", json!(0.9))])?;
                // The first place along them clear of windows and pipes.
                for k in 0..6 {
                    let s = from + (to - from) * ((draw.unit() + f64::from(k)) / 6.0);
                    let start = a.wall.from.with_y(high) + e * s;
                    let ends = [(start, a.wall.yaw), (start + n * gap, c.wall.yaw)];
                    let clear = ends.iter().all(|&(foot, yaw)| {
                        let p = Patch {
                            foot: foot - DVec3::Y * 0.1,
                            yaw,
                            half: 0.12,
                            tall: 0.2,
                        };
                        self.taken.iter().all(|t| !p.meets(t))
                    });
                    if clear {
                        let at = (start + n * (gap / 2.0)).with_y(high - size.y);
                        let yaw = a.wall.yaw - std::f64::consts::FRAC_PI_2;
                        if self.hang(a.cell, &line, at, yaw) {
                            break;
                        }
                    }
                }
                break;
            }
        }
        Ok(())
    }
}
