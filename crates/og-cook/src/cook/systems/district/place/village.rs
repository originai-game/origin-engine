//! A village (`use: "village"`): lanes that meet at a green, and houses along
//! them in yards of their own. [`plan`] decides where everything is, in the
//! plane; the lanes and the ground under each building then join a terrain as
//! a district's streets and lots do ([`terrain::streets`]), and [`build`] stands the buildings
//! ([`Settlement`]) and what is about them on the ground that leaves. A
//! village that names no terrain brings its own ([`land`]).
use super::outhouse::{Open, Outhouse};
use super::settlement::{PORCH, Settlement, Stands};
use super::*;
use crate::cook::systems::district::parse::{OnTerrain, on_terrain};
use crate::cook::systems::district::terrain::Relief;
use og_core::math::double::{atan2, sin_cos};
use og_render_data::instances::{Instance, InstanceSet};
use og_shape::generators::layout::{Layout, Lot, Street};
use std::f64::consts::{PI, TAU};

/// Metres across its own land.
const LAND: f64 = 320.0;
/// Metres from a lane's edge to the yards along it.
const VERGE: f64 = 1.2;
/// How far from its green a village reaches.
const REACH: f64 = 78.0;
/// Metres its navmesh goes past its yards.
const ROUND: f64 = 5.0;
/// The layers of its own land.
const MEADOW: u32 = 0;
const TRODDEN: u32 = 1;
const SOIL: u32 = 2;

/// Draws from a seed.
pub(super) struct Draw(u64);

impl Draw {
    pub fn new(seed: u64, what: &str) -> Draw {
        let what = og_core::hash::hash_bytes(what.as_bytes());
        Draw(og_core::hash::hash_words([seed, what]))
    }

    pub fn unit(&mut self) -> f64 {
        f64::from(og_core::hash::unit24_of64(og_core::hash::splitmix64_next(
            &mut self.0,
        )))
    }

    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    pub fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f64) as usize).min(n - 1)
    }
}

/// What runs along a yard's sides.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bound {
    Fence,
    Hedge,
    Open,
}

/// A building in its yard: its kind, its size, and its middle in the yard's
/// frame, metres right of the front's middle and in from it.
#[derive(Clone, Copy, Debug)]
struct House {
    kind: usize,
    size: [f64; 2],
    /// One storey, where its author asks for no number.
    low: bool,
    at: DVec2,
    /// How far it is turned from facing the lane squarely.
    turn: f64,
    look: Look,
    beside: Beside,
}

/// What is built by a house on its garden's side.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Beside {
    Nothing,
    /// Against its gable, so far out from it and so long.
    LeanTo([f64; 2]),
    /// On its own, its middle in the yard's frame.
    Shed(DVec2),
}

/// A shed's size.
const SHED: [f64; 2] = [3.0, 2.2];

/// How a house of `size` of one storey or more looks, by its own draw.
fn look(d: &mut Draw, low: bool) -> Look {
    let look = Look {
        overhang: d.range(0.3, 0.55),
        ..Look::default()
    };
    match d.unit() {
        x if x < 0.6 => Look {
            angle: if low {
                d.range(42.0, 52.0)
            } else {
                d.range(36.0, 47.0)
            },
            ..look
        },
        x if x < 0.82 => Look {
            roof: "hip",
            angle: d.range(38.0, 47.0),
            ..look
        },
        _ => Look {
            roof: "gambrel",
            angle: d.range(60.0, 66.0),
            upper: d.range(26.0, 32.0),
            rise: d.range(1.5, 1.9),
            ..look
        },
    }
}

/// A yard on a lane, its front towards it.
#[derive(Clone, Debug)]
struct Yard {
    /// The middle of its front, and the way out of it to the lane.
    front: DVec2,
    out: DVec2,
    wide: f64,
    deep: f64,
    lane: usize,
    bound: Bound,
    seed: u64,
    /// None: a field.
    house: Option<House>,
}

impl Yard {
    fn yaw(&self) -> f64 {
        atan2(self.out.x, self.out.y)
    }

    /// Metres right of its front's middle, seen from within, and in from it.
    fn of(&self, p: DVec2) -> DVec2 {
        self.front + DVec2::new(self.out.y, -self.out.x) * p.x - self.out * p.y
    }

    /// A rectangle in its house's frame, metres right of the house's middle
    /// and in from it, cornered as [`Self::quad`] is.
    fn about(&self, h: &House, x: [f64; 2], z: [f64; 2]) -> [DVec2; 4] {
        let (s, c) = sin_cos(-h.turn);
        [[x[0], z[0]], [x[0], z[1]], [x[1], z[1]], [x[1], z[0]]]
            .map(|p| self.of(h.at + DVec2::new(c * p[0] - s * p[1], s * p[0] + c * p[1])))
    }

    /// Which side of its house its garden is on: 1 right of it, seen from
    /// within.
    fn garden(h: &House) -> f64 {
        if h.at.x > 0.0 { -1.0 } else { 1.0 }
    }

    /// The level ground its buildings stand on, room to walk round them.
    fn pads(&self) -> Vec<[DVec2; 4]> {
        let Some(h) = &self.house else {
            return Vec::new();
        };
        let ([x, z], s) = (h.size.map(|s| s / 2.0), Self::garden(h));
        let mut wide = [-x - 0.9, x + 0.9];
        if let Beside::LeanTo([out, _]) = h.beside {
            wide[usize::from(s > 0.0)] += s * out;
        }
        let front = -z - if h.look.porch { PORCH + 0.5 } else { 1.1 };
        let mut all = vec![self.about(h, wide, [front, z + 0.9])];
        if let Beside::Shed(at) = h.beside {
            let [x, z] = SHED.map(|s| s / 2.0 + 0.3);
            all.push([[-x, -z], [-x, z], [x, z], [x, -z]].map(|p| self.of(at + DVec2::from(p))));
        }
        all
    }

    /// Its corners, `more` metres out all round, counter-clockwise in x and z.
    fn quad(&self, more: f64) -> [DVec2; 4] {
        let x = self.wide / 2.0 + more;
        let (a, b) = (-more, self.deep + more);
        [[-x, a], [-x, b], [x, b], [x, a]].map(|p| self.of(p.into()))
    }
}

/// Where everything of a village is.
pub(crate) struct Village {
    lanes: Vec<Street>,
    /// The green's middle and radius.
    green: (DVec2, f64),
    yards: Vec<Yard>,
    /// Where its first lane comes in and goes out, and the ways into it there.
    ends: [(DVec2, DVec2); 2],
    /// What its navmesh covers.
    span: (DVec2, DVec2),
    kinds: Vec<Building>,
    pub on: OnTerrain,
    /// Whether the terrain is its own.
    own: bool,
    /// Whether its lanes paint no layer of a terrain that is not.
    bare: bool,
}

/// How far `p` is from the line `points`.
pub(super) fn off(points: &[DVec2], p: DVec2) -> f64 {
    let near = |w: &[DVec2]| {
        let e = w[1] - w[0];
        let t = ((p - w[0]).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0);
        p.distance(w[0] + e * t)
    };
    points.windows(2).map(near).fold(f64::INFINITY, f64::min)
}

/// Whether two convex quadrilaterals meet.
fn meet(p: &[DVec2; 4], q: &[DVec2; 4]) -> bool {
    let parts = |a: &[DVec2; 4], b: &[DVec2; 4]| {
        (0..4).any(|i| {
            let n = (a[(i + 1) % 4] - a[i]).perp();
            let far = |r: &[DVec2; 4]| {
                (r.iter()).fold((f64::INFINITY, f64::NEG_INFINITY), |m, v| {
                    (m.0.min(v.dot(n)), m.1.max(v.dot(n)))
                })
            };
            let (a, b) = (far(a), far(b));
            a.1 <= b.0 || b.1 <= a.0
        })
    };
    !parts(p, q) && !parts(q, p)
}

/// How far a quadrilateral is from the line `points`; 0: it is crossed.
fn apart(q: &[DVec2; 4], points: &[DVec2]) -> f64 {
    let ring = [q[0], q[1], q[2], q[3], q[0]];
    let mut least = q
        .iter()
        .map(|p| off(points, *p))
        .fold(f64::INFINITY, f64::min);
    for w in points.windows(2) {
        least = least.min(off(&ring, w[0])).min(off(&ring, w[1]));
        let thin = (w[1] - w[0]).normalize_or_zero().perp() * 1e-3;
        if meet(q, &[w[0], w[1], w[1] + thin, w[0] + thin]) {
            return 0.0;
        }
    }
    least
}

/// The points each `step` metres along `points`, and the way on at each.
pub(super) fn stations(points: &[DVec2], step: f64) -> Vec<(DVec2, DVec2)> {
    let (mut out, mut left) = (Vec::new(), 0.0);
    for w in points.windows(2) {
        let (e, len) = ((w[1] - w[0]).normalize_or_zero(), w[0].distance(w[1]));
        let mut at = left;
        while at < len {
            out.push((w[0] + e * at, e));
            at += step;
        }
        left = at - len;
    }
    out
}

/// The lanes of a village that says none: one through it, one round its green
/// and two off them; and the green.
fn lanes(seed: u64, width: f64, through: f64) -> (Vec<Vec<DVec2>>, (DVec2, f64)) {
    let mut d = Draw::new(seed, "lanes");
    let (s, c) = sin_cos(d.range(-0.5, 0.5));
    let turned = |p: DVec2| DVec2::new(c * p.x - s * p.y, s * p.x + c * p.y);
    let waves = [(d.range(7.0, 11.0), 33.0), (d.range(1.5, 3.0), 13.0)]
        .map(|(high, long)| (high, long, d.range(0.0, TAU)));
    let wave = |x: f64| {
        (waves.iter())
            .map(|(high, long, at)| high * (sin_cos(x / long + at).0 - sin_cos(*at).0))
            .sum::<f64>()
    };
    const STEP: f64 = 5.0;
    let n = (through / STEP) as i32;
    let first: Vec<DVec2> = (-n..=n)
        .map(|i| f64::from(i) * STEP)
        .map(|x| turned(DVec2::new(x, wave(x))))
        .collect();
    let way = (first[n as usize + 1] - first[n as usize - 1]).normalize();
    // The green lies where the lane bends away from it.
    let radius = 10.0;
    let round = radius + width / 2.0 + 0.5;
    let bend = first[n as usize + 3] + first[n as usize - 3] - first[n as usize] * 2.0;
    let side = way.perp()
        * if bend.dot(way.perp()) > 0.0 {
            -1.0
        } else {
            1.0
        };
    let green = first[n as usize] + side * round;
    // No circle: drawn out along the lane, and uneven.
    let (long, at) = (d.range(1.15, 1.4), d.range(0.0, TAU));
    let about = |a: f64| {
        let (s, c) = sin_cos(a);
        let r = round * (1.0 + 0.09 * (1.0 - c) * (0.6 + sin_cos(2.0 * a + at).0));
        green + way * (s * r * long) - side * (c * r)
    };
    let ring = (2..=22).map(|i| about(f64::from(i) * TAU / 24.0)).collect();
    // Off a lane from `from`, `long` metres `to` and wandering.
    let mut wander = |from: DVec2, to: DVec2, long: f64| {
        let (high, at) = (d.range(3.0, 5.5), d.range(0.0, TAU));
        let n = (long / STEP) as i32;
        (0..=n)
            .map(|i| f64::from(i) * STEP)
            .map(|x| {
                from + to * x + to.perp() * (high * (sin_cos(x / 14.0 + at).0 - sin_cos(at).0))
            })
            .collect::<Vec<_>>()
    };
    let lean = |v: DVec2, by: f64| (v + v.perp() * by).normalize();
    let one = PI + if seed % 2 == 0 { 0.6 } else { -0.6 };
    let from = about(one);
    let up = wander(from, lean((from - green).normalize(), 0.1), 62.0);
    let at = n + if seed % 3 == 0 { 8 } else { -8 };
    let from = first[at as usize];
    let on = (first[at as usize + 1] - first[at as usize - 1]).normalize();
    let away = on.perp() * if on.perp().dot(side) > 0.0 { -1.0 } else { 1.0 };
    let down = wander(from, lean(away, 0.25), 52.0);
    (vec![first, ring, up, down], (green, radius))
}

/// Lays village `rel` out as `d` says.
pub(crate) fn plan(rel: &str, d: &mut PlaceInput) -> Result<Village, String> {
    if d.size.is_some() || d.storeys.is_some() || d.rooms.is_some() {
        return Err("a village has no size, storeys or rooms: its plan's buildings have".into());
    }
    if d.land.is_some() {
        return Err("land: a village lies on a desert's by its plan.terrain".into());
    }
    let none = Default::default();
    let seed = u64::from(d.seed.unwrap_or(0));
    let terrain = d.plan.as_mut().and_then(|p| p.terrain.take());
    let plan = d.plan.as_ref().unwrap_or(&none);
    for (said, what) in [
        (plan.street.is_some(), "street"),
        (plan.kerb.is_some(), "kerb"),
        (plan.lots.is_some(), "lots"),
    ] {
        if said {
            return Err(format!("plan.{what} is a street's: a village has lanes"));
        }
    }
    if plan.at.is_some() {
        return Err("plan.at is a castle's: a village lies where its plan.lanes do".into());
    }
    let own = terrain.is_none();
    let (on, bare) = {
        let mut t = match terrain {
            Some(t) => t,
            None => {
                serde_json::from_value(json!({"terrain": {"$ogRef": format!("{rel}#terrain")}}))
                    .map_err(|e| e.to_string())?
            }
        };
        // Two ruts with grass between them, and a verge that falls away. Only
        // its own land's layers are known.
        let layer = |l: u32| own.then_some(l);
        let part = |name: &str, width: f64, top: [f64; 2], layer: Option<u32>| json!({"name": name, "width": width, "top": {"x": top[0], "y": top[1]}, "layer": layer});
        let section = json!({"under": "shaped", "parts": [
            part("crown", 0.45, [0.05, 0.03], layer(MEADOW)),
            part("rut", 0.45, [-0.035, -0.035], layer(TRODDEN)),
            part("side", 0.8, [0.02, 0.0], layer(TRODDEN)),
            part("pavement", 1.0, [0.0, 0.0], layer(TRODDEN)),
            part("verge", 0.8, [0.0, -0.05], layer(MEADOW)),
        ]});
        let bare = t.section.is_none() && !own;
        if t.section.is_none() {
            t.section = Some(serde_json::from_value(section).map_err(|e| e.to_string())?);
        }
        if t.vary.is_none() {
            let vary = json!({"seed": seed as u32, "wavelength": 30, "holes": 1});
            t.vary = Some(serde_json::from_value(vary).map_err(|e| e.to_string())?);
        }
        t.smooth.get_or_insert(24.0);
        t.bank.get_or_insert(5.0);
        (on_terrain(t)?, bare)
    };
    let kinds = super::town::kinds(d, "village")?;
    let width = (plan.lanes.iter().flatten())
        .filter_map(|l| l.width)
        .reduce(f64::max)
        .unwrap_or(3.4);
    let (lines, green) = match &plan.lanes {
        Some(l) => {
            let lines: Vec<Vec<DVec2>> = (l.iter())
                .map(|l| l.points.iter().copied().map(DVec2::from_array).collect())
                .collect();
            if lines.iter().any(|l| l.len() < 2) {
                return Err("plan.lanes: a lane has two points or more".into());
            }
            // Beside the first one's middle.
            let all = stations(&lines[0], 1.0);
            let (at, way) = all[all.len() / 2];
            (lines, (at + way.perp() * (10.5 + width / 2.0), 10.0))
        }
        None => lanes(seed, width, if own { LAND / 2.0 } else { REACH + 10.0 }),
    };
    let green = (plan.green).map_or(green, |[x, z, r]| (DVec2::new(x, z), r));
    let name = |i: usize| {
        let said = plan.lanes.as_ref().and_then(|l| l[i].name.clone());
        said.unwrap_or_else(|| format!("lane-{}", i + 1))
    };
    let lanes: Vec<Street> = (lines.into_iter().enumerate())
        .map(|(i, points)| Street {
            name: name(i),
            points,
            width,
            sidewalk: 0.0,
        })
        .collect();
    let mut v = Village {
        lanes,
        green,
        yards: Vec::new(),
        ends: [(DVec2::ZERO, DVec2::X); 2],
        span: (DVec2::ZERO, DVec2::ZERO),
        kinds,
        on,
        own,
        bare,
    };
    v.share_out(
        seed,
        plan.count.unwrap_or(12),
        plan.setback.unwrap_or([3.5, 2.0, 7.0]),
    )?;
    v.close()?;
    Ok(v)
}

/// A yard before it is placed: what it takes, by its front's middle and the
/// way out of it.
type Wants<'a> = &'a dyn Fn(DVec2, DVec2, usize) -> Yard;

impl Village {
    /// Whether `y` is clear of the lanes, of the green and, by `gap` metres,
    /// of the other yards.
    fn clear(&self, y: &Yard, gap: f64) -> bool {
        let q = y.quad(0.0);
        let wide = y.quad(gap);
        let ring = [q[0], q[1], q[2], q[3], q[0]];
        q.iter().all(|p| p.distance(self.green.0) < REACH + 14.0)
            && self.yards.iter().all(|o| !meet(&wide, &o.quad(0.0)))
            && off(&ring, self.green.0) > self.green.1
            && !inside(&q, self.green.0, 0.0)
            && (self.lanes.iter()).all(|l| apart(&q, &l.points) > l.width / 2.0 + VERGE * 0.7)
    }

    /// Everywhere a yard can front a lane: its front's middle, the way out of
    /// it and its lane.
    fn fronts(&self) -> Vec<(DVec2, DVec2, usize)> {
        let mut all = Vec::new();
        for (n, l) in self.lanes.iter().enumerate() {
            for (p, way) in stations(&l.points, 1.5) {
                for side in [way.perp(), -way.perp()] {
                    let front = p + side * (l.width / 2.0 + VERGE);
                    if front.distance(self.green.0) < REACH {
                        all.push((front, -side, n));
                    }
                }
            }
        }
        all
    }

    /// Its yards: each kind of building once, the largest nearest the green,
    /// then the rest by `share`, thicker near it, and fields where they end.
    fn share_out(
        &mut self,
        seed: u64,
        count: u32,
        [front, side, back]: [f64; 3],
    ) -> Result<(), String> {
        let mut d = Draw::new(seed, "yards");
        let fronts = self.fronts();
        let sizes: Vec<[f64; 2]> = (self.kinds.iter())
            .map(|k| k.size.or(uses::usual(k.r#use).map(|u| u.0)))
            .map(|s| s.expect("a building's use"))
            .collect();
        let kinds = self.kinds.clone();
        let home = |d: &mut Draw, kind: usize, roomy: f64| {
            let k = &kinds[kind];
            let mut own = Draw(og_core::hash::hash_words([d.0, 0x6c6f_6f6b]));
            let free = k.storeys.is_none() && k.rooms.is_none() && k.r#use == Use::House;
            let low = match k.storeys {
                Some(n) => n == 1,
                None => k.r#use == Use::Shop || (free && own.unit() < 0.45),
            };
            // A house of one storey is longer and shallower.
            let [w, h] = match (k.size, k.r#use) {
                (None, Use::House) => {
                    let (w, h) = match low {
                        true => (own.range(10.8, 13.0), own.range(7.0, 8.2)),
                        false => (own.range(9.4, 11.4), own.range(7.6, 9.0)),
                    };
                    [w, h].map(|v| (v * 10.0).round() / 10.0)
                }
                _ => sizes[kind],
            };
            let mut look = look(&mut own, low);
            let shelter = own.unit();
            look.porch = shelter < 0.4;
            look.canopy = !look.porch && shelter < 0.75;
            let (by, there) = (own.unit(), own.unit());
            // One long side of its yard is the garden's.
            let spare = d.range(0.0, 7.0) * roomy;
            let to = [-1.0, 1.0][d.below(2)] * spare / 2.0;
            let set = front + d.range(0.0, 1.0).powi(2) * 6.0 * roomy;
            let deep = set + h + back + d.range(0.0, 6.0) * roomy;
            let turn = d.range(-0.09, 0.09);
            // From its gable to its garden's fence.
            let room = side + spare;
            let beside = match by {
                x if x < 0.45 && room > 2.1 => {
                    Beside::LeanTo([(room - 0.4).min(2.5), (h * 0.55).min(4.2)])
                }
                x if x < 0.85 && room > 4.9 => {
                    let across = w / 2.0 + side + spare / 2.0 - 0.6 - SHED[0] / 2.0;
                    let s = if to > 0.0 { -1.0 } else { 1.0 };
                    Beside::Shed(DVec2::new(s * across, set + h * (0.4 + 0.5 * there)))
                }
                _ => Beside::Nothing,
            };
            look.blank = matches!(beside, Beside::LeanTo(_));
            let bound = match d.unit() {
                x if x < 0.55 => Bound::Fence,
                x if x < 0.8 => Bound::Hedge,
                _ => Bound::Open,
            };
            let seed = og_core::hash::splitmix64_next(&mut d.0);
            move |front: DVec2, out: DVec2, lane: usize| Yard {
                front,
                out,
                wide: w + 2.0 * side + spare,
                deep,
                lane,
                bound,
                seed,
                house: Some(House {
                    kind,
                    size: [w, h],
                    low: low && free,
                    at: DVec2::new(to, set + h / 2.0),
                    turn,
                    look,
                    beside,
                }),
            }
        };
        let mut order: Vec<usize> = (0..sizes.len()).collect();
        order.sort_by(|a, b| sizes[*b][0].total_cmp(&sizes[*a][0]));
        for k in order {
            let want = home(&mut d, k, 0.0);
            let by = |y: &Yard| y.of(y.house.expect("its house").at).distance(self.green.0);
            let nearest = (fronts.iter())
                .map(|(p, out, lane)| want(*p, *out, *lane))
                .filter(|y| self.clear(y, 1.5))
                .min_by(|a, b| by(a).total_cmp(&by(b)));
            let Some(mut y) = nearest else {
                let [wide, deep] = sizes[k];
                return Err(format!(
                    "plan.buildings: no place along the lanes is left for the {} of {wide} by {deep} m, which needs a yard {:.1} m wide and {:.1} m deep (plan.setback) or more lane",
                    format!("{:?}", self.kinds[k].r#use).to_lowercase(),
                    wide + 2.0 * side,
                    deep + front + back,
                ));
            };
            if self.kinds[k].r#use != Use::House {
                y.bound = Bound::Open;
            }
            self.yards.push(y);
        }
        let share = |k: usize| self.kinds[k].share.unwrap_or(1.0);
        let shares: Vec<f64> = (0..sizes.len()).map(share).collect();
        let all: f64 = shares.iter().sum();
        /// How many times a yard is thrown down before there is no room.
        const THROWS: u32 = 6000;
        let place = |v: &mut Village, d: &mut Draw, want: Wants<'_>, gap: f64, near: bool| {
            let (p, out, lane) = fronts[d.below(fronts.len())];
            let far = p.distance(v.green.0);
            // Fields begin where the houses thin out.
            let odds = match near {
                true => -(far - v.green.1).max(0.0) / 24.0,
                false => (far - REACH * 0.8) / 12.0,
            };
            let y = want(p, out, lane);
            let takes = d.unit() < og_core::math::double::exp(odds) && v.clear(&y, gap);
            if takes {
                v.yards.push(y);
            }
            takes
        };
        for _ in 0..THROWS {
            if all <= 0.0 || self.yards.len() >= count as usize {
                break;
            }
            let mut at = d.unit() * all;
            let k = (shares.iter()).position(|s| {
                at -= s;
                at < 0.0
            });
            let want = home(&mut d, k.unwrap_or(shares.len() - 1), 1.0);
            let gap = 1.0 + d.unit().powi(3) * 9.0;
            place(self, &mut d, &want, gap, true);
        }
        let mut fields = 0;
        for _ in 0..THROWS {
            if fields >= count.div_ceil(4) {
                break;
            }
            let (wide, deep) = (d.range(15.0, 24.0), d.range(13.0, 20.0));
            let bound = [Bound::Fence, Bound::Open, Bound::Hedge][d.below(3)];
            let seed = og_core::hash::splitmix64_next(&mut d.0);
            let want = |front: DVec2, out: DVec2, lane: usize| Yard {
                front,
                out,
                wide,
                deep,
                lane,
                bound,
                seed,
                house: None,
            };
            fields += u32::from(place(self, &mut d, &want, 2.5, false));
        }
        Ok(())
    }

    /// Finds where its first lane comes in and goes out, and what its
    /// navmesh covers.
    fn close(&mut self) -> Result<(), String> {
        let all = stations(&self.lanes[0].points, 1.0);
        let near = |p: DVec2| {
            p.distance(self.green.0) < self.green.1 + 12.0
                || (self.yards.iter()).any(|y| off(&y.quad(0.0), p) < 14.0)
        };
        let first = all.iter().position(|(p, _)| near(*p));
        let last = all.iter().rposition(|(p, _)| near(*p));
        let (Some(first), Some(last)) = (first, last) else {
            return Err("plan.lanes: the first lane passes neither the green nor a yard".into());
        };
        self.ends = [(all[first].0, all[first].1), (all[last].0, -all[last].1)];
        let green = DVec2::splat(self.green.1);
        let corners = (self.yards.iter().flat_map(|y| y.quad(0.0)))
            .chain(self.ends.iter().map(|e| e.0))
            .chain([self.green.0 - green, self.green.0 + green]);
        let (lo, hi) = corners.fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |a, p| {
            (a.0.min(p), a.1.max(p))
        });
        self.span = ((lo - ROUND).floor(), (hi + ROUND).ceil());
        Ok(())
    }

    /// Whether it lies on land of its own.
    pub fn own(&self) -> bool {
        self.own
    }

    /// Its lanes, and the ground its buildings stand on, as a layout has
    /// streets and lots.
    pub fn layout(&self) -> Layout {
        // The ground is level under a house, not all over its yard: what is
        // left of the yard has room to come down to the lane.
        let lots = self.yards.iter().flat_map(|y| {
            y.pads().into_iter().map(|pad| Lot {
                block: 0,
                street: y.lane,
                footprint: pad.to_vec(),
                sides: Vec::new(),
                joined: Vec::new(),
                frontage: y.wide,
                depth: y.deep,
                seed: y.seed,
            })
        });
        Layout {
            streets: self.lanes.clone(),
            lots: lots.collect(),
            ..Layout::default()
        }
    }

    /// Its yards and its green.
    pub fn grounds(&self) -> impl Iterator<Item = Vec<DVec2>> {
        let (at, radius) = self.green;
        let green = (0..16).map(move |i| {
            let (s, c) = sin_cos(f64::from(i) * TAU / 16.0);
            at + DVec2::new(c, s) * radius
        });
        (self.yards.iter().map(|y| y.quad(0.0).to_vec())).chain([green.collect()])
    }

    /// The beds of a yard's garden or of a field: each one's middle, the way
    /// it runs and its length, in the yard's frame.
    fn beds(&self, y: &Yard) -> Vec<(DVec2, bool, f64)> {
        let mut d = Draw::new(y.seed, "beds");
        let x = y.wide / 2.0 - 1.3;
        let (from, to, half) = match y.house {
            // Behind the house, a way left round them, and room for a tree.
            Some(h) if d.unit() < 0.75 => {
                let half = (x - d.range(0.0, 2.5)).min(5.5);
                (h.at.y + h.size[1] / 2.0 + 2.2, y.deep - 1.2, half)
            }
            Some(_) => return Vec::new(),
            None => (1.5, y.deep - 1.2, x),
        };
        let to_side = d.range(-1.0, 1.0) * (x - half);
        let n = ((to - from) / 1.9).floor().max(0.0) as usize;
        (0..n)
            .map(|i| from + 1.9 * (i as f64 + 0.5))
            .map(|z| (DVec2::new(to_side, z), true, (2.0 * half).floor()))
            .filter(|b| b.2 >= 3.0)
            .collect()
    }

    /// Its own land: rolling meadow, trodden where people walk and dug where
    /// they grow things.
    pub fn land(&self, seed: u32) -> Value {
        let xy = |p: DVec2| json!({"x": p.x, "y": p.y});
        let mut edits = Vec::new();
        let mut paint = |area: Value, falloff: f64, layer: u32, strength: f64| {
            edits.push(json!({
                "kind": "paint", "area": area, "falloff": falloff, "layer": layer, "strength": strength,
            }));
        };
        let path = |points: &[DVec2], width: f64| json!({"kind": "path", "width": width, "points": points.iter().map(|p| xy(*p)).collect::<Vec<_>>()});
        // To the well and round it.
        let (green, _) = self.green;
        paint(
            json!({"kind": "circle", "centre": xy(green), "radius": 2.6}),
            1.6,
            TRODDEN,
            1.0,
        );
        let near = (stations(&self.lanes[0].points, 1.0).into_iter())
            .map(|s| s.0)
            .min_by(|a, b| a.distance(green).total_cmp(&b.distance(green)))
            .expect("a lane");
        paint(path(&[near, green], 1.0), 0.8, TRODDEN, 0.9);
        for y in &self.yards {
            if let Some(h) = y.house {
                let [x, z] = h.size.map(|s| s / 2.0);
                let about = |m: f64| {
                    let at = y.about(&h, [-x - m, x + m], [-z - m, z + m]);
                    json!({"kind": "polygon", "points": at.map(xy)})
                };
                paint(about(0.2), 0.7, TRODDEN, 1.0);
                let door = y.of(DVec2::new(h.at.x, h.at.y - z - 0.6));
                let gate = y.of(DVec2::new(h.at.x, -VERGE - 0.5));
                paint(path(&[gate, door], 1.1), 0.7, TRODDEN, 0.9);
                let along = [-x + 0.6, x - 0.6].map(|a| y.of(h.at + DVec2::new(a, -z - 0.7)));
                paint(path(&along, 1.0), 0.8, TRODDEN, 0.8);
            }
            for (at, _, long) in self.beds(y) {
                let ends = [-long / 2.0, long / 2.0].map(|a| y.of(at + DVec2::new(a, 0.0)));
                paint(path(&ends, 1.1), 0.35, SOIL, 1.0);
            }
        }
        let samples = (LAND * 2.0) as u32 + 1;
        // People settle where the land lies easy.
        let eased = json!({
            "kind": "flatten", "area": {"kind": "circle", "centre": xy(green), "radius": 40},
            "falloff": 75, "strength": 0.6,
        });
        json!({
            "generate": {
                "size": {"x": LAND, "y": LAND}, "columns": samples, "rows": samples, "seed": seed.wrapping_add(1),
                "noise": {"minHeight": 0, "maxHeight": 7, "octaves": 3, "frequency": 1.2, "gain": 0.3},
                "stages": [
                    {"kind": "edit", "edits": [eased]},
                    {"kind": "materials", "rules": [{"layer": MEADOW, "bands": [{"input": "slope", "max": 60, "fade": 5}]},
                        {"layer": TRODDEN, "weight": 2, "bands": [{"input": "slope", "min": 24, "fade": 8, "breakup": 9}]}]},
                    {"kind": "edit", "edits": edits},
                ],
            },
            "heightBlend": 0.25,
            "layers": [
                {"color": [0.07, 0.085, 0.03], "roughness": 0.95, "tile": 3},
                {"color": [0.2, 0.15, 0.095], "roughness": 0.95, "tile": 2.6},
                {"color": [0.075, 0.05, 0.03], "roughness": 0.95, "tile": 2},
            ],
        })
    }
}

/// The plants of a village by model, and where each stands.
struct Plants {
    /// Each one's name, its file.model's items and whether it is a tree.
    names: Vec<(&'static str, Value, bool)>,
    set: Vec<Instance>,
}

impl Plants {
    fn new() -> Plants {
        // A model each, so that no two trees side by side are the same.
        let plant =
            |desc: Value| json!([{"name": "plant", "input": {"kind": "plant", "desc": desc}}]);
        let tree = |kind: &str, seed: u32, stand: u32| {
            plant(json!({"kind": kind, "seed": seed, "stand": stand, "variants": 1}))
        };
        let herb =
            |kind: &str, seed: u32| plant(json!({"kind": kind, "seed": seed, "variants": 1}));
        let stone = |seed: u32, color: [f64; 3]| {
            json!([
                {"name": "rock", "input": {"kind": "material", "desc": {"color": color, "roughness": 0.95}}},
                {"name": "stone", "input": {"kind": "part", "desc": {"material": "rock", "geometry": {
                    "kind": "rockGeometry", "desc": {"size": {"x": 1, "y": 0.55, "z": 0.8}, "seed": seed, "detail": 1, "physics": false},
                }}}},
            ])
        };
        Plants {
            names: vec![
                ("oak-1", tree("oak", 3, 0), true),
                ("oak-2", tree("oak", 11, 8), true),
                ("birch-1", tree("birch", 4, 5), true),
                ("birch-2", tree("birch", 9, 0), true),
                ("shrub-1", herb("shrub", 6), false),
                ("shrub-2", herb("shrub", 13), false),
                ("fern", herb("fern", 2), false),
                ("daisy", herb("daisy", 5), false),
                ("tulip", herb("tulip", 7), false),
                ("stone-1", stone(3, [0.25, 0.235, 0.2]), false),
                ("stone-2", stone(8, [0.19, 0.175, 0.15]), false),
                ("stone-3", stone(15, [0.3, 0.27, 0.22]), false),
            ],
            set: Vec::new(),
        }
    }

    fn put(&mut self, name: &str, at: DVec3, yaw: f64, scale: f64) {
        let kind = self
            .names
            .iter()
            .position(|n| n.0 == name)
            .expect("a plant");
        self.set.push(Instance::new(
            at.as_vec3(),
            DQuat::from_rotation_y(yaw).as_quat(),
            Vec3::splat(scale as f32),
            kind as u16,
            0,
        ));
    }
}

/// A bed dug over: a low back of earth `long` metres along x.
fn bed(long: f64) -> Mesh {
    const ACROSS: [[f64; 2]; 5] = [
        [-0.55, -0.06],
        [-0.36, 0.07],
        [0.0, 0.11],
        [0.36, 0.07],
        [0.55, -0.06],
    ];
    let mut m = Mesh::default();
    let rings = [(0.0, 0.0), (0.3, 1.0), (long - 0.3, 1.0), (long, 0.0)];
    for (x, up) in rings {
        for [z, y] in ACROSS {
            let y = if up > 0.0 { y } else { -0.06 };
            let n = DVec3::new((x - long / 2.0).signum() * (1.0 - up), 1.0, z * 1.1).normalize();
            m.positions
                .push([(x - long / 2.0) as f32, y as f32, z as f32]);
            m.normals.push(n.as_vec3().to_array());
            m.uvs.push([x as f32, z as f32]);
        }
    }
    for i in 0..rings.len() as u32 - 1 {
        for j in 0..4 {
            let a = i * 5 + j;
            m.indices.extend([a, a + 1, a + 6, a, a + 6, a + 5]);
        }
    }
    m
}

/// Paving round a well, its middle left out of nobody's way.
fn paving(radius: f64) -> Mesh {
    const SIDES: u32 = 28;
    let mut m = Mesh::default();
    m.positions.push([0.0, 0.05, 0.0]);
    m.normals.push([0.0, 1.0, 0.0]);
    m.uvs.push([0.0, 0.0]);
    for (y, r) in [(0.05, radius - 0.06), (-0.3, radius)] {
        for i in 0..SIDES {
            let (s, c) = sin_cos(f64::from(i) * TAU / f64::from(SIDES));
            let p = DVec2::new(c, s) * r;
            m.positions.push([p.x as f32, y, p.y as f32]);
            m.normals.push([0.0, 1.0, 0.0]);
            m.uvs.push([p.x as f32, p.y as f32]);
        }
    }
    for i in 0..SIDES {
        let (a, b) = (1 + i, 1 + (i + 1) % SIDES);
        m.indices
            .extend([0, b, a, a, b, b + SIDES, a, b + SIDES, a + SIDES]);
    }
    m
}

/// Builds village `v` on `relief`, the ground its terrain leaves it.
pub(crate) fn build(
    rel: &str,
    d: &PlaceInput,
    v: &Village,
    materials: &[Material],
    relief: &Relief,
    form: Form,
) -> Result<Output, String> {
    known(d)?;
    let on = |p: DVec2| DVec3::new(p.x, relief.at(p), p.y);
    let seed = d.seed.unwrap_or(0);
    let (lo, hi) = v.span;
    if !(relief.inside(lo) && relief.inside(hi)) {
        return Err(format!(
            "plan.terrain: the village lies from ({}, {}) to ({}, {}) m, past the edge of `{}`",
            lo.x, lo.y, hi.x, hi.y, v.on.id
        ));
    }
    let facing = |v: DVec2| atan2(v.x, v.y);
    let mut stand = Stand::new(rel, d, materials);
    let mut entities = Vec::new();
    let still = json!({"position": [0, 0, 0]});
    if v.own {
        let land = json!({"$ogRef": v.on.id});
        entities.push(json!({
            "name": format!("{rel}/land"),
            "components": {
                "og.Transform": still,
                "og.Terrain": {"data": land},
                "og.Collider": {"shape": "heightfield", "mesh": land},
                "og.GroundCover": {"data": land, "layers": 1 << MEADOW, "roadMin": 0.2},
            },
        }));
    }

    // Where one starts, and where enemies come from: where its lane comes in
    // and where it goes out.
    let main = &v.lanes[0];
    let [(from, dir), (far, back)] = v.ends;
    let start = on(from);
    let size = v.lanes[0].width;
    let abreast = (size / 0.8).floor().max(1.0) as u32;
    let (green, radius) = v.green;
    let well = |p: DVec2| {
        let to = (p - green).normalize_or(DVec2::Y);
        on(green + to * 2.1)
    };
    let meets = well(from);
    let spots = Spots {
        rows: vec![
            json!({"id": "start", "values": {
                "kind": "start", "position": start.to_array(), "yaw": facing(dir), "street": main.name,
            }}),
            json!({"id": "spawn-lane", "values": {
                "kind": "spawn", "position": on(far).to_array(), "yaw": facing(back), "street": main.name,
                "size": [size, 3.0, 4.0], "capacity": abreast * 5,
            }}),
            json!({"id": "green", "values": {
                "kind": "meet", "position": meets.to_array(), "yaw": facing(green - from),
                "size": [radius, 3.0, radius], "capacity": 12,
            }}),
        ],
        reach: navmesh::Reach {
            start: start.as_vec3(),
            goals: vec![
                navmesh::Goal {
                    what: "where its lane goes out".into(),
                    at: vec![on(far).as_vec3()],
                    slack: 0.25,
                },
                navmesh::Goal {
                    what: "the well on the green".into(),
                    at: vec![meets.as_vec3()],
                    slack: 0.5,
                },
            ],
        },
    };
    let heights = (v.yards.iter())
        .flat_map(|y| y.quad(ROUND))
        .chain([lo, hi, green])
        .map(|p| relief.at(p));
    let low = heights.clone().fold(f64::INFINITY, f64::min).floor() - 3.0;
    let high = heights.fold(f64::NEG_INFINITY, f64::max).ceil() + 16.0;
    let corner = DVec3::new(lo.x, low, lo.y);

    let paved = format!("{rel}#paving");
    stand.model(&paved, "pavement", &paving(2.3), seed.into())?;
    entities.push(json!({
        "name": format!("{rel}/paving"), "model": {"$ogRef": paved}, "static": true,
        "components": {"og.Transform": {"position": on(green).to_array()}},
    }));
    let mut plants = Plants::new();
    let mut beds = 0;
    for y in &v.yards {
        for (at, _, long) in v.beds(y) {
            let id = format!("{rel}#bed-{long}");
            if !stand.raiser.models.iter().any(|(m, _)| *m == id) {
                stand.model(&id, "ground", &bed(long), seed.into())?;
            }
            // Along the ground it is dug in.
            let [a, b] = [-0.5, 0.5].map(|t| on(y.of(at + DVec2::new(t * long, 0.0))));
            let turn =
                DQuat::from_rotation_y(y.yaw()) * DQuat::from_rotation_z(atan2(b.y - a.y, long));
            beds += 1;
            entities.push(json!({
                "name": format!("{rel}/bed-{beds}"), "model": {"$ogRef": id}, "static": true,
                "components": {"og.Transform": {
                    "position": ((a + b) / 2.0).to_array(),
                    "quaternion": turn.as_quat().to_array(),
                }},
            }));
        }
    }

    let mut all = Settlement::new(rel, d, stand, corner, spots, form);
    if v.bare {
        all.warnings.push(format!(
            "plan.terrain.section: the lanes paint no layer of `{}`, so only their ruts show: give its parts the layer of trodden earth",
            v.on.id
        ));
    }
    all.entities = entities;
    for (n, y) in v.yards.iter().enumerate() {
        let Some(h) = &y.house else { continue };
        let middle = y.of(h.at);
        let behind = y.deep - h.at.y - h.size[1] / 2.0;
        let beside = (y.wide - h.size[0]) / 2.0 - h.at.x.abs();
        let at = Stands {
            name: format!("building-{n}"),
            street: &v.lanes[y.lane].name,
            seed: y.seed,
            to: Move {
                to: on(middle),
                yaw: y.yaw() + h.turn,
            },
            yard: [beside, behind],
            look: h.look,
            about: by(h),
        };
        let mut kind = v.kinds[h.kind].clone();
        if h.low {
            // All its rooms are on the ground.
            let rooms = json!([{"purpose": "living", "share": 1.8}, {"purpose": "kitchen"}, {"purpose": "bedroom"}]);
            kind.storeys = Some(1);
            kind.rooms = serde_json::from_value(rooms).map_err(|e| e.to_string())?;
        }
        all.raise(&kind, h.size, at)?;
    }
    furnish(v, &mut all, &mut plants, &on)?;
    let mut out = all.finish(&main.name)?;
    if v.own {
        woods(v, &mut plants, relief, seed.into());
    }

    // The plants: a set of copies, drawn and collided with by kind.
    let set = json!({"$ogRef": format!("{rel}#{}", scene::INSTANCES)});
    for (k, (name, items, tall)) in plants.names.iter().enumerate() {
        if !plants.set.iter().any(|i| usize::from(i.kind) == k) {
            continue;
        }
        let id = format!("{rel}#{name}");
        let mut components = json!({
            "og.Transform": still,
            "og.GroundCover": {"instances": set, "kind": k, "colorVariation": 0.12, "hueVariation": 0.06},
            "og.CoverModel": {"model": {"$ogRef": id}, "sway": if name.starts_with("stone") { 0.0 } else { 1.0 }},
        });
        if *tall {
            components["og.Collider"] = json!({
                "shape": "cylinder", "radius": 0.3, "height": 3.0, "offset": [0.0, 1.3, 0.0],
                "instances": set, "instanceKind": k,
            });
        }
        let entity = json!({"name": format!("{rel}/{name}"), "components": components});
        (out.scene.entities).push(serde_json::from_value(entity).map_err(|e| e.to_string())?);
        out.props.push((
            id,
            json!({"kind": "geometry", "desc": {
                "options": {"impostor": tall},
                "items": items,
            }}),
        ));
    }
    out.instances = Some(InstanceSet::new([0.0; 3], plants.set));
    out.nav["terrains"] = json!([{"terrain": {"$ogRef": v.on.id}}]);
    out.nav["bounds"] = json!({
        "min": corner.to_array(), "max": [hi.x, high, hi.y],
    });
    out.streets = terrain::lines(&v.layout(), Some(relief));
    Ok(out)
}

/// What is built by house `h`, in its frame.
fn by(h: &House) -> Vec<Outhouse> {
    /// How far a lean-to's posts are let into the wall.
    const INTO: f64 = 0.06;
    let (s, front) = (
        Yard::garden(h),
        Open {
            front: true,
            ..Open::default()
        },
    );
    match h.beside {
        Beside::Nothing => Vec::new(),
        // Towards the back, its lower side and its way in outwards.
        Beside::LeanTo([out, long]) => vec![Outhouse {
            name: "lean-to",
            size: [long, out + INTO],
            low: 2.05,
            angle: 24.0,
            open: front,
            at: DVec2::new(
                s * (h.size[0] / 2.0 + (out - INTO) / 2.0),
                -(h.size[1] - long) / 2.0 + 0.3,
            ),
            yaw: s * PI / 2.0,
        }],
        // Open to the lane under the higher side of its roof.
        Beside::Shed(at) => {
            let (sin, cos) = sin_cos(h.turn);
            let p = at - h.at;
            let p = DVec2::new(cos * p.x - sin * p.y, sin * p.x + cos * p.y);
            vec![Outhouse {
                name: "shed",
                size: SHED,
                low: 1.95,
                angle: 17.0,
                open: Open {
                    back: true,
                    ..Open::default()
                },
                at: DVec2::new(p.x, -p.y),
                yaw: PI - h.turn,
            }]
        }
    }
}

/// What stands about the yards and on the green.
fn furnish(
    v: &Village,
    all: &mut Settlement<'_>,
    plants: &mut Plants,
    on: &dyn Fn(DVec2) -> DVec3,
) -> Result<(), String> {
    let (green, radius) = v.green;
    let kind = |all: &Settlement<'_>, name: &str, n: usize| -> Result<usize, String> {
        let of: Vec<usize> = all.first()?.called(name).map(|t| t.0).collect();
        Ok(of[n % of.len()])
    };
    let mut d = Draw::new(v.yards[0].seed, "about");
    let put = |all: &mut Settlement<'_>, name: &str, n: usize, p: DVec2, yaw: f64, s: DVec3| {
        let kind = kind(all, name, n)?;
        all.outside.push((0, kind, Move { to: on(p), yaw }, s));
        Ok::<_, String>(())
    };
    // The well in the green's middle, a great tree to one side of it with a
    // seat under it, a trough and a lamp by the lane.
    let lane = v.ends[0].0 - green;
    let a = atan2(lane.x, lane.y);
    let about = |turn: f64, far: f64| {
        let (s, c) = sin_cos(a + turn);
        (green + DVec2::new(s, c) * far, a + turn)
    };
    put(all, "well", 0, green, a, DVec3::ONE)?;
    let (tree, _) = about(2.5, radius * 0.62);
    plants.put("oak-1", on(tree), d.range(0.0, TAU), 0.72);
    let (p, yaw) = about(2.0, radius * 0.5);
    put(all, "seat", 0, p, yaw + PI, DVec3::ONE)?;
    let (p, yaw) = about(-1.1, radius * 0.72);
    put(all, "trough", 0, p, yaw + 1.2, DVec3::ONE)?;
    let (p, yaw) = about(0.9, radius * 0.8);
    put(all, "streetlamp", 0, p, yaw, DVec3::ONE)?;

    // Stones and weeds the wheels have left along the lanes' edges, more of
    // them in some places than in others.
    let mut d = Draw::new(v.yards[0].seed, "verge");
    for (n, l) in v.lanes.iter().enumerate() {
        let clear = |p: DVec2| {
            (v.lanes.iter().enumerate())
                .all(|(k, o)| k == n || off(&o.points, p) > o.width / 2.0 + 0.3)
        };
        for (at, (p, way)) in stations(&l.points, 0.55).into_iter().enumerate() {
            if p.distance(green) > REACH + 40.0 {
                continue;
            }
            let thick = 0.5 + 0.5 * sin_cos(at as f64 * 0.11 + n as f64).0;
            for side in [-1.0, 1.0] {
                let what = d.unit();
                let edge = l.width / 2.0 + 0.9 * d.unit().powi(2) - 0.12;
                let (turn, size) = (d.range(0.0, TAU), d.unit());
                let p = p + way.perp() * (side * edge);
                if !clear(p) {
                    continue;
                }
                if what < 0.2 + 0.4 * thick {
                    let name = ["stone-1", "stone-2", "stone-3"][at % 3];
                    let across = 0.05 + 0.17 * size.powi(3);
                    plants.put(name, on(p) - DVec3::Y * (across * 0.12), turn, across);
                } else if what > 0.94 - 0.16 * thick && edge > l.width / 2.0 + 0.2 {
                    let name = ["fern", "daisy", "shrub-2"][at % 3];
                    let scale = [0.3, 0.9, 0.2][at % 3] * (0.7 + 0.5 * size);
                    plants.put(name, on(p), turn, scale);
                }
            }
        }
    }

    for y in &v.yards {
        let mut d = Draw::new(y.seed, "yard");
        // One hand made all of its fence.
        let made = d.below(3);
        let x = y.wide / 2.0;
        let yaw = y.yaw();
        // Its sides from the front's left corner round to its right one, and
        // the front either side of the way to the door.
        let gate = y.house.map_or(d.range(-0.3, 0.3) * y.wide, |h| h.at.x);
        let open = 1.0;
        let sides = [
            ([-x, 0.0], [-x, y.deep]),
            ([-x, y.deep], [x, y.deep]),
            ([x, y.deep], [x, 0.0]),
            ([x, 0.0], [gate + open, 0.0]),
            ([gate - open, 0.0], [-x, 0.0]),
        ]
        .map(|(a, b)| (DVec2::from(a), DVec2::from(b)));
        for (n, (a, b)) in sides.into_iter().enumerate() {
            let long = a.distance(b);
            let e = (b - a) / long.max(1e-9);
            let bound = match y.bound {
                // A hedge is at the back of an open yard too.
                Bound::Open if n == 1 && y.house.is_some() => Bound::Hedge,
                Bound::Hedge if n > 2 => Bound::Fence,
                b => b,
            };
            match bound {
                Bound::Open => {}
                Bound::Fence => {
                    let panels = (long / 2.4).round().max(1.0);
                    if long < 1.0 {
                        continue;
                    }
                    let (p, q) = (y.of(a), y.of(b));
                    let way = (q - p).normalize();
                    for i in 0..panels as usize {
                        let at = p.lerp(q, (i as f64 + 0.5) / panels);
                        let s = DVec3::new(long / (panels * 2.4), 1.0, 1.0);
                        put(all, "fence", made, at, atan2(-way.y, way.x), s)?;
                    }
                }
                Bound::Hedge => {
                    let n = (long / 0.8).round() as usize;
                    for i in 0..n {
                        let at = a + e * (long * (i as f64 + 0.5) / n as f64);
                        let at = at + e.perp() * d.range(-0.12, 0.12);
                        let name = ["shrub-1", "shrub-2"][d.below(2)];
                        plants.put(name, on(y.of(at)), d.range(0.0, TAU), d.range(0.55, 0.8));
                    }
                }
            }
        }
        // What grows in its beds, a kind to a bed.
        for (at, _, long) in v.beds(y) {
            let (name, each, scale) = [
                ("fern", 0.5, 0.5),
                ("shrub-1", 0.75, 0.32),
                ("fern", 0.4, 0.34),
                ("tulip", 0.3, 0.9),
                ("shrub-2", 0.6, 0.25),
            ][d.below(5)];
            let n = ((long - 0.6) / each).floor() as usize;
            for row in [-0.24, 0.24] {
                for i in 0..n {
                    if d.unit() < 0.06 {
                        continue;
                    }
                    let along = (i as f64 + 0.5 - n as f64 / 2.0) * each + d.range(-0.06, 0.06);
                    let p = y.of(at + DVec2::new(along, row + d.range(-0.05, 0.05)));
                    let up = DVec3::Y * 0.06;
                    plants.put(
                        name,
                        on(p) + up,
                        d.range(0.0, TAU),
                        scale * d.range(0.8, 1.2),
                    );
                }
            }
        }
        let Some(h) = y.house else { continue };
        // A tree in a corner behind the house, clear of its roof, and
        // flowers under its front.
        let side = Yard::garden(&h);
        if d.unit() < 0.8 {
            let name = ["birch-2", "oak-1", "birch-1"][d.below(3)];
            let p = DVec2::new(side * (x - 1.6), y.deep - d.range(1.4, 2.4));
            plants.put(name, on(y.of(p)), d.range(0.0, TAU), d.range(0.4, 0.55));
        }
        // What the outbuilding keeps dry.
        let kept = match h.beside {
            Beside::Nothing => None,
            Beside::LeanTo([_, long]) => Some((
                h.at + DVec2::new(
                    side * (h.size[0] / 2.0 + 0.5),
                    (h.size[1] - long) / 2.0 - 0.3,
                ),
                DVec2::new(0.0, long / 2.0 - 0.6),
                yaw + h.turn + side * PI / 2.0,
            )),
            Beside::Shed(at) => Some((
                at + DVec2::new(0.0, SHED[1] / 2.0 - 0.55),
                DVec2::new(SHED[0] / 2.0 - 0.65, 0.0),
                yaw,
            )),
        };
        if let Some((middle, half, facing)) = kept {
            for (t, name) in [(-1.0, "barrel"), (0.0, "crate"), (1.0, "sack")] {
                let n = d.below(4);
                put(
                    all,
                    if n == 0 { "crate" } else { name },
                    n,
                    y.of(middle + half * t),
                    facing + d.range(-0.15, 0.15),
                    DVec3::ONE,
                )?;
            }
        }
        if v.kinds[h.kind].r#use == Use::Tavern {
            let p = DVec2::new(side * (x - 1.3), h.at.y - h.size[1] / 2.0 - 1.4);
            put(
                all,
                "cart",
                0,
                y.of(p),
                yaw + d.range(-0.3, 0.3),
                DVec3::ONE,
            )?;
        }
        for _ in 0..14 {
            let across = d.range(-0.5, 0.5) * h.size[0];
            let front = h.at.y - h.size[1] / 2.0;
            let p = DVec2::new(h.at.x + across, front * d.range(0.15, 0.6));
            if (p.x - gate).abs() > 1.2 {
                plants.put("daisy", on(y.of(p)), d.range(0.0, TAU), d.range(0.8, 1.2));
            }
        }
    }
    Ok(())
}

/// The woods about a village: none near its yards, a few trees and bushes at
/// their edge and closer together the further out.
fn woods(v: &Village, plants: &mut Plants, relief: &Relief, seed: u64) {
    /// Metres between two trees.
    const APART: f64 = 5.5;
    let mut d = Draw::new(seed, "woods");
    let half = LAND / 2.0 - 2.0;
    let mut stood: BTreeMap<(i64, i64), Vec<DVec2>> = BTreeMap::new();
    let cell = |p: DVec2| ((p.x / APART).floor() as i64, (p.y / APART).floor() as i64);
    // Groves and clearings.
    let turns: Vec<(DVec2, f64)> = (0..5)
        .map(|_| {
            let (s, c) = sin_cos(d.range(0.0, TAU));
            (DVec2::new(c, s) / d.range(9.0, 17.0), d.range(0.0, TAU))
        })
        .collect();
    let thick = |p: DVec2| {
        (turns.iter())
            .map(|(k, at)| sin_cos(k.dot(p) + at).0)
            .sum::<f64>()
            / 5.0
    };
    for _ in 0..9000 {
        let p = DVec2::new(d.range(-half, half), d.range(-half, half));
        let near = (v.yards.iter())
            .map(|y| {
                let q = y.quad(0.0);
                let ring = [q[0], q[1], q[2], q[3], q[0]];
                if inside(&q, p, 0.0) {
                    0.0
                } else {
                    off(&ring, p)
                }
            })
            .fold(p.distance(v.green.0) - v.green.1, f64::min);
        let lane = (v.lanes.iter())
            .map(|l| off(&l.points, p) - l.width / 2.0)
            .fold(f64::INFINITY, f64::min);
        if near < 6.0 || lane < 2.5 {
            continue;
        }
        let odds = ((near - 6.0) / 45.0).min(1.0) + thick(p) * 0.9;
        let (i, j) = cell(p);
        let crowded = (i - 1..=i + 1)
            .flat_map(|i| (j - 1..=j + 1).map(move |j| (i, j)))
            .filter_map(|c| stood.get(&c))
            .flatten()
            .any(|q| q.distance(p) < APART);
        if d.unit() > odds || crowded {
            continue;
        }
        stood.entry((i, j)).or_default().push(p);
        let at = DVec3::new(p.x, relief.at(p) - 0.05, p.y);
        let edge = near < 26.0;
        let yaw = d.range(0.0, TAU);
        if edge && d.unit() < 0.5 {
            plants.put(
                ["shrub-1", "shrub-2"][d.below(2)],
                at,
                yaw,
                d.range(0.8, 1.4),
            );
            continue;
        }
        let name = match d.unit() {
            u if u < 0.3 => "birch-1",
            u if u < 0.45 => "birch-2",
            u if u < 0.6 => "oak-1",
            _ => "oak-2",
        };
        let grown = if edge {
            d.range(0.4, 0.7)
        } else {
            d.range(0.65, 1.0)
        };
        plants.put(name, at, yaw, grown);
    }
}
