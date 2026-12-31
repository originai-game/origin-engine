//! Lays cloth over a body: round the trunk and each limb it is widened by
//! its ease, bridges hollows and falls from what sticks out, then settles
//! smooth without sinking into what is under it.
use super::super::raster::draw;
use super::super::suit::Suit;
use super::super::{Model, Shaped};
use crate::generators::vertex_normals;
use glam::DVec3;
use og_core::math::double::{atan2, cos};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

/// Directions round a tube, and its rows' distance in metres.
const ROUND: usize = 72;
const ROW: f64 = 0.01;
/// How near cloth comes to what is under it.
pub(super) const GAP: f64 = 0.003;
/// How far above the ankle the front of a trouser leg starts to go with the
/// foot, and how far ahead of it that is its front.
const ABOVE: f64 = 0.1;
const FRONT: f64 = 0.05;
/// Passes of settling.
const SETTLE: usize = 24;

pub(super) fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub(super) fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// The wearer, and the outside of what they already have on.
pub(super) struct Body<'a> {
    pub shaped: &'a Shaped,
    pub suit: &'a Suit,
    /// Over the model's vertices: the suit's surface and its outermost cover.
    pub rest: Vec<DVec3>,
    pub over: Vec<DVec3>,
    /// Where that cover is cloth, what moves it and what each shape of a bend
    /// adds to it.
    pub clad: Vec<Option<Clad>>,
    pub faces: Vec<[u32; 3]>,
    pub near: Vec<Vec<u32>>,
    /// Each vertex's share of each arm, each leg and each foot, left first.
    pub arms: [Vec<f64>; 2],
    pub legs: [Vec<f64>; 2],
    pub feet: [Vec<f64>; 2],
    /// Faces of shoes, which cloth clears.
    pub solids: Vec<[DVec3; 3]>,
    /// Heights of the crotch, the armpits and the narrowest of the trunk.
    pub crotch: f64,
    pub armpit: f64,
    pub waist: f64,
}

/// Cloth at a vertex of the body.
#[derive(Clone)]
pub(super) struct Clad {
    pub joints: [u16; 4],
    pub weights: [f32; 4],
    pub bent: Vec<DVec3>,
}

/// How cloth lies along a tube: by a height or a distance along it, what it
/// is wider than the body by.
pub(super) struct Hang<'a> {
    pub ease: &'a dyn Fn(f64) -> f64,
    /// How far it bridges the hollows there, 0 to 1.
    pub bridge: &'a dyn Fn(f64) -> f64,
    /// 0 follows what is under it, 1 falls straight.
    pub hang: f64,
}

impl<'a> Body<'a> {
    pub fn new(m: &Model, shaped: &'a Shaped, suit: &'a Suit) -> Result<Self, String> {
        let n = m.template.len();
        let rest = suit.positions[..n].to_vec();
        let faces: Vec<[u32; 3]> = suit
            .faces
            .iter()
            .filter(|t| t.iter().all(|&i| (i as usize) < n))
            .copied()
            .collect();
        let mut near = vec![Vec::new(); n];
        for t in &faces {
            for k in 0..3 {
                near[t[k] as usize].extend([t[(k + 1) % 3], t[(k + 2) % 3]]);
            }
        }
        for k in &mut near {
            k.sort_unstable();
            k.dedup();
        }
        let find = |name: &str| {
            let at = shaped.bones.iter().position(|b| b.name == name);
            at.ok_or_else(|| format!("the human's skeleton has no bone '{name}'"))
        };
        let share = |top: usize| -> Vec<f64> {
            let under: Vec<bool> = (0..shaped.bones.len())
                .map(|i| {
                    core::iter::successors(Some(i), |&i| shaped.bones[i].parent).any(|i| i == top)
                })
                .collect();
            (0..n)
                .map(|i| {
                    (0..4)
                        .filter(|&k| under[suit.joints[i][k] as usize])
                        .map(|k| f64::from(suit.weights[i][k]))
                        .sum()
                })
                .collect()
        };
        let both = |a: &str, b: &str| -> Result<[Vec<f64>; 2], String> {
            Ok([share(find(a)?), share(find(b)?)])
        };
        let arms = both("leftUpperArm", "rightUpperArm")?;
        let legs = both("leftUpperLeg", "rightUpperLeg")?;
        let feet = both("leftFoot", "rightFoot")?;
        let lowest = |test: &dyn Fn(usize) -> bool| {
            (0..n)
                .filter(|&i| !near[i].is_empty() && test(i))
                .map(|i| rest[i].y)
                .fold(f64::INFINITY, f64::min)
        };
        let hips = shaped.bones[find("leftUpperLeg")?].head.y;
        let crotch = lowest(&|i| rest[i].x.abs() < 0.008 && rest[i].y > 0.6 * hips);
        let armpit = lowest(&|i| (0.4..0.6).contains(&arms[0][i]));
        let (low, high) = (find("spine")?, find("chest")?);
        let waist = (shaped.bones[low].head.y + shaped.bones[high].head.y) / 2.0;
        Ok(Self {
            shaped,
            suit,
            over: rest.clone(),
            clad: vec![None; n],
            rest,
            faces,
            near,
            arms,
            legs,
            feet,
            solids: Vec::new(),
            crotch,
            armpit,
            waist,
        })
    }

    pub fn head(&self, bone: &str) -> DVec3 {
        let at = self.shaped.bones.iter().find(|b| b.name == bone);
        at.map_or(DVec3::ZERO, |b| b.head)
    }

    pub fn bone(&self, name: &str) -> u16 {
        let at = self.shaped.bones.iter().position(|b| b.name == name);
        at.unwrap_or(0) as u16
    }

    /// The middle of a vertex's neighbours.
    pub fn mean(&self, at: &[DVec3], i: usize) -> DVec3 {
        let k = &self.near[i];
        if k.is_empty() {
            return at[i];
        }
        k.iter().map(|&k| at[k as usize]).sum::<DVec3>() / k.len() as f64
    }

    /// The faces of the left or the right shoe.
    fn shoe(&self, side: usize) -> Vec<[DVec3; 3]> {
        let sign = [1.0, -1.0][side];
        let own = self.solids.iter().filter(|t| t[0].x * sign > 0.0);
        own.copied().collect()
    }

    /// Lets the ends of trouser legs out until they lie over the shoes.
    pub fn over_shoes(&self, at: &mut [DVec3]) {
        // Enough for single laces, which stand up between the cloth's points.
        let close = Hang {
            ease: &|_| 0.08,
            bridge: &|_| 1.0,
            hang: 0.0,
        };
        for (k, side) in ["left", "right"].iter().enumerate() {
            let shoe = self.shoe(k);
            if shoe.is_empty() {
                continue;
            }
            let ankle = self.head(&format!("{side}Foot"));
            let none = vec![0.0; at.len()];
            let tube = Tube::new(self, ankle, DVec3::NEG_Y, &none, &shoe, &close, false);
            let places: Vec<Option<Place>> = (0..at.len())
                .map(|i| (self.legs[k][i] > 0.5).then(|| tube.place(at[i])))
                .collect();
            let mut lets: Vec<f64> = places
                .iter()
                .map(|c| {
                    c.as_ref().map_or(0.0, |c| {
                        if c.along < tube.first {
                            0.0
                        } else {
                            (tube.radius(c.along, c.round) - c.radius).max(0.0)
                        }
                    })
                })
                .collect();
            // Above the shoe the cloth comes out to it by degrees.
            for _ in 0..SETTLE {
                let next = (0..at.len()).map(|i| {
                    let near = &self.near[i];
                    let sum: f64 = near.iter().map(|&j| lets[j as usize]).sum();
                    lets[i].max(sum / near.len().max(1) as f64)
                });
                lets = next.collect();
            }
            for ((p, c), by) in at.iter_mut().zip(&places).zip(&lets) {
                if let Some(c) = c {
                    *p += c.out * *by;
                }
            }
        }
    }

    /// Cloth over all of the body, widened round the trunk, the arms and the
    /// legs, and left close where there is none of these. `held` tells how
    /// firmly it is fastened to a point of what is under it.
    pub fn lay(
        &self,
        held: &dyn Fn(DVec3) -> f64,
        trunk: &Hang<'_>,
        arm: Option<&Hang<'_>>,
        leg: Option<&Hang<'_>>,
    ) -> Vec<DVec3> {
        let n = self.rest.len();
        let limbs: Vec<f64> = (0..n)
            .map(|i| {
                let legs = if leg.is_some() {
                    self.legs[0][i] + self.legs[1][i]
                } else {
                    0.0
                };
                self.arms[0][i] + self.arms[1][i] + legs
            })
            .collect();
        let core: Vec<f64> = limbs.iter().map(|l| (1.0 - l).max(0.0)).collect();
        let hips = self.head("hips");
        let up = Tube::new(
            self,
            DVec3::new(0.0, 0.0, hips.z),
            DVec3::Y,
            &core,
            &[],
            trunk,
            true,
        );
        let mut tubes = vec![(up, core)];
        for (k, side) in ["left", "right"].iter().enumerate() {
            let line = |from: &str, to: &str| {
                let a = self.head(&format!("{side}{from}"));
                (a, (self.head(&format!("{side}{to}")) - a).normalize())
            };
            if let Some(h) = arm {
                let (from, way) = line("UpperArm", "Hand");
                let of = &self.arms[k];
                tubes.push((Tube::new(self, from, way, of, &[], h, false), of.clone()));
            }
            if let Some(h) = leg {
                let (from, way) = line("UpperLeg", "Foot");
                let of = &self.legs[k];
                let shoe = self.shoe(k);
                tubes.push((Tube::new(self, from, way, of, &shoe, h, false), of.clone()));
            }
        }
        // Which way is out, where a navel or a fold of skin has its own idea.
        let mut round = self.over.clone();
        let mut relax = |passes: usize| {
            for _ in 0..passes {
                let next = (0..n).map(|i| (round[i] + self.mean(&round, i)) * 0.5);
                round = next.collect();
            }
            round.clone()
        };
        let round = relax(12);
        let even = relax(30);
        let normals = vertex_normals(&round, self.faces.as_flattened());
        let mut at: Vec<DVec3> = (0..n)
            .map(|i| {
                if self.near[i].is_empty() {
                    return self.over[i];
                }
                // Skin crowds in a hollow; the cloth over it lies even.
                let p = even[i] + normals[i] * (self.over[i] - even[i]).dot(normals[i]);
                let mut to = p;
                for (tube, share) in &tubes {
                    if share[i] > 0.0 {
                        // On top of a shoulder the body runs across the tube,
                        // and there is no telling how wide it is.
                        let across = normals[i].dot(tube.way).max(0.0);
                        let steep = smooth(((1.0 - across * across).max(0.0).sqrt() - 0.45) / 0.4);
                        let c = tube.place(p);
                        let steep = mix(steep, 1.0, (tube.bridge)(c.along));
                        let whole = tube.radius(c.along, c.round);
                        to += c.out * ((whole - c.radius) * share[i] * steep);
                        // Between the legs the body closes the trunk with a
                        // floor, which cloth that hangs over them lacks.
                        if leg.is_none() && tube.way == DVec3::Y {
                            let floor = 1.0 - smooth((c.radius / whole - 0.45) / 0.25);
                            to.y -= 0.2 * floor * smooth((hips.y - p.y) / 0.05);
                        }
                    }
                }
                to
            })
            .collect();
        // Trousers reach over the foot, where there is nothing to lie on.
        let bare = |i: usize| leg.is_some() && self.feet[0][i] + self.feet[1][i] > 0.05;
        let grip: Vec<f64> = self.over.iter().map(|p| held(*p)).collect();
        for _ in 0..SETTLE {
            let next: Vec<DVec3> = (0..n)
                .map(|i| {
                    if self.near[i].is_empty() {
                        return at[i];
                    }
                    let mut p = (at[i] + self.mean(&at, i)) * 0.5;
                    if !bare(i) {
                        let deep = (p - self.over[i]).dot(normals[i]);
                        p += normals[i] * (GAP - deep).max(0.0);
                    }
                    p = p.lerp(self.over[i] + normals[i] * GAP, grip[i]);
                    // A leg stays on its own side.
                    if leg.is_some() {
                        for (side, sign) in [(0, 1.0), (1, -1.0)] {
                            if self.legs[side][i] > 0.6 {
                                p.x = sign * (p.x * sign).max(0.002);
                            }
                        }
                    }
                    p
                })
                .collect();
            at = next;
        }
        at
    }

    /// What moves the cloth: the bones of the body under it, but where one of
    /// the trouser `legs` passes the ankle, the shin's. Its front lies on the
    /// shoe and goes with the foot, which would else come through it.
    pub fn carried(&self, legs: Option<&Vec<DVec3>>) -> (Vec<[u16; 4]>, Vec<[f32; 4]>) {
        let n = self.rest.len();
        let mut joints = self.suit.joints[..n].to_vec();
        let mut weights = self.suit.weights[..n].to_vec();
        if let Some(at) = legs {
            for (k, side) in ["left", "right"].iter().enumerate() {
                let shin = self.bone(&format!("{side}LowerLegTwist3"));
                let foot: Vec<u16> = ["Foot", "Toes"]
                    .map(|b| self.bone(&format!("{side}{b}")))
                    .to_vec();
                let ankle = self.head(&format!("{side}Foot"));
                let ahead = self.head(&format!("{side}Toes")) - ankle;
                let ahead = DVec3::new(ahead.x, 0.0, ahead.z).normalize();
                for i in (0..n).filter(|&i| self.legs[k][i] > 0.5) {
                    let o = at[i] - ankle;
                    let on = smooth((ABOVE - o.y) / ABOVE) * smooth(o.dot(ahead) / FRONT);
                    if on == 0.0 && self.feet[k][i] == 0.0 {
                        continue;
                    }
                    let mut sum: BTreeMap<u16, f64> = BTreeMap::new();
                    for (j, w) in joints[i].iter().zip(weights[i]) {
                        let j = if foot.contains(j) { shin } else { *j };
                        *sum.entry(j).or_default() += f64::from(w) * (1.0 - on);
                    }
                    *sum.entry(foot[0]).or_default() += on;
                    (joints[i], weights[i]) = super::super::suit::heaviest(&sum);
                }
            }
        }
        (joints, weights)
    }
}

/// Cylinder coordinates about a line.
pub(super) struct Place {
    pub along: f64,
    /// 0 to `ROUND`.
    pub round: f64,
    pub radius: f64,
    pub out: DVec3,
}

/// A surface round a line, as its distance from the line.
pub(super) struct Tube<'a> {
    bridge: &'a dyn Fn(f64) -> f64,
    from: DVec3,
    way: DVec3,
    front: DVec3,
    side: DVec3,
    first: f64,
    rows: usize,
    at: Vec<f64>,
}

impl<'a> Tube<'a> {
    /// Cloth round the part of the body that `share` gives most of, and
    /// `solids`; `up` tells that the line rises, so cloth falls against it.
    fn new(
        body: &Body<'_>,
        from: DVec3,
        way: DVec3,
        share: &[f64],
        solids: &[[DVec3; 3]],
        hang: &Hang<'a>,
        up: bool,
    ) -> Self {
        let front = (DVec3::Z - way * way.z).normalize();
        let mut tube = Self {
            bridge: hang.bridge,
            from,
            way,
            front,
            side: way.cross(front),
            first: 0.0,
            rows: 0,
            at: Vec::new(),
        };
        let own = |i: usize| share[i] >= 0.5 && body.feet[0][i] + body.feet[1][i] < 0.5;
        let mut corners: Vec<[DVec3; 3]> = body
            .faces
            .iter()
            .filter(|t| t.iter().all(|&i| own(i as usize)))
            .map(|t| t.map(|i| body.over[i as usize]))
            .collect();
        corners.extend(solids);
        let along = |p: &DVec3| (*p - from).dot(way);
        let (low, high) = corners
            .as_flattened()
            .iter()
            .map(along)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
                (a.min(x), b.max(x))
            });
        if low > high {
            return tube;
        }
        tube.first = low;
        tube.rows = ((high - low) / ROW).ceil() as usize + 1;
        tube.draw(&corners);
        tube.widen(hang, up);
        tube
    }

    pub fn place(&self, p: DVec3) -> Place {
        let o = p - self.from;
        let along = o.dot(self.way);
        let off = o - self.way * along;
        let radius = off.length();
        let turn = atan2(off.dot(self.side), off.dot(self.front)) / TAU;
        Place {
            along,
            round: (turn + if turn < 0.0 { 1.0 } else { 0.0 }) * ROUND as f64,
            radius,
            out: if radius > 1e-9 {
                off / radius
            } else {
                self.front
            },
        }
    }

    fn draw(&mut self, corners: &[[DVec3; 3]]) {
        let n = ROUND as f64;
        let mut flat: Vec<DVec3> = Vec::with_capacity(corners.len() * 6);
        for t in corners {
            let c = t.map(|p| self.place(p));
            let first = c[0].round;
            let own = c.map(|c| {
                // The short way round from the first corner.
                let turns = ((c.round - first) / n).round();
                DVec3::new(
                    c.round - turns * n,
                    (c.along - self.first) / ROW + 0.5,
                    -c.radius,
                )
            });
            for shift in [0.0, n, -n] {
                let moved = own.map(|p| p + DVec3::X * shift);
                if moved.iter().any(|p| p.x >= -1.0 && p.x <= n + 1.0) {
                    flat.extend(moved);
                }
            }
        }
        let faces: Vec<[u32; 3]> = (0..flat.len() as u32 / 3)
            .map(|k| [3 * k, 3 * k + 1, 3 * k + 2])
            .collect();
        let seen = draw(&faces, ROUND, self.rows, |i| {
            flat[i as usize] + DVec3::X * 0.5
        });
        self.at = seen
            .depth
            .iter()
            .map(|d| if d.is_finite() { -d } else { f64::NAN })
            .collect();
        // Gaps in a row take the line between its ends, empty rows the last.
        for row in 0..self.rows {
            let r = &mut self.at[row * ROUND..][..ROUND];
            let known: Vec<usize> = (0..ROUND).filter(|&k| !r[k].is_nan()).collect();
            for (x, &a) in known.iter().enumerate() {
                let b = known[(x + 1) % known.len()];
                let span = if b > a { b - a } else { b + ROUND - a };
                for k in 1..span {
                    let t = k as f64 / span as f64;
                    r[(a + k) % ROUND] = mix(r[a], r[b], t);
                }
            }
        }
        for row in 1..self.rows {
            if self.at[row * ROUND].is_nan() {
                self.at
                    .copy_within((row - 1) * ROUND..row * ROUND, row * ROUND);
            }
        }
        for row in (0..self.rows.saturating_sub(1)).rev() {
            if self.at[row * ROUND].is_nan() {
                self.at
                    .copy_within((row + 1) * ROUND..(row + 2) * ROUND, row * ROUND);
            }
        }
    }

    fn widen(&mut self, hang: &Hang<'_>, up: bool) {
        let turn = |k: usize| cos(TAU * k as f64 / ROUND as f64);
        let turns: Vec<f64> = (0..ROUND).map(turn).collect();
        let apart = |a: usize, b: usize| turns[(a + ROUND - b) % ROUND];
        let bare = self.at.clone();
        for row in 0..self.rows {
            let r = &bare[row * ROUND..][..ROUND];
            // The hull: how far the row reaches each way, and what no reach
            // cuts off.
            let reach: Vec<f64> = (0..ROUND)
                .map(|a| (0..ROUND).map(|b| r[b] * apart(a, b)).fold(0.0, f64::max))
                .collect();
            let along = self.first + row as f64 * ROW;
            let (wider, bridge) = (1.0 + (hang.ease)(along), (hang.bridge)(along));
            for a in 0..ROUND {
                let hull = (0..ROUND)
                    .filter(|&b| apart(a, b) > 0.2)
                    .map(|b| reach[b] / apart(a, b))
                    .fold(f64::INFINITY, f64::min);
                self.at[row * ROUND + a] = mix(r[a], hull, bridge) * wider + GAP;
            }
        }
        if hang.hang > 0.0 {
            let slack = ROW * 0.5 * (1.0 - hang.hang) / hang.hang;
            for k in 1..self.rows {
                let (row, above) = if up {
                    (self.rows - 1 - k, self.rows - k)
                } else {
                    (k, k - 1)
                };
                for a in 0..ROUND {
                    let held = self.at[above * ROUND + a] - slack;
                    let own = &mut self.at[row * ROUND + a];
                    *own = own.max(held);
                }
            }
        }
        for _ in 0..4 {
            let was = self.at.clone();
            for row in 1..self.rows.saturating_sub(1) {
                for a in 0..ROUND {
                    let i = row * ROUND + a;
                    let next = (was[i - ROUND] + was[i] * 2.0 + was[i + ROUND]) / 4.0;
                    self.at[i] = next.max(bare[i] + GAP);
                }
            }
        }
    }

    pub fn radius(&self, along: f64, round: f64) -> f64 {
        if self.rows == 0 {
            return 0.0;
        }
        let row = ((along - self.first) / ROW).clamp(0.0, self.rows as f64 - 1.0);
        let (r, a) = (row.floor() as usize, round.floor() as usize);
        let (tr, ta) = (row - r as f64, round - a as f64);
        let of = |r: usize, a: usize| self.at[r.min(self.rows - 1) * ROUND + a % ROUND];
        mix(
            mix(of(r, a), of(r, a + 1), ta),
            mix(of(r + 1, a), of(r + 1, a + 1), ta),
            tr,
        )
    }
}
