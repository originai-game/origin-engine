//! Walls laid stone by stone: the mechanism, never a style. A wall is a
//! ring or a line of faces seen from outside; the game states its courses,
//! its joints, its openings and where it has broken off, and one layout
//! ([`lay`]) answers for everything made from it:
//!
//! - **Stones** (`stone.rs`): each a block with eased edges and chipped
//!   corners. A thick wall is two leaves of stones over a core; the stones
//!   beside an opening run through it on every other course, and at a
//!   sharp corner the two walls' stones take the corner in turns.
//! - **Openings**: a flat head under a lintel or an arc of wedges
//!   (voussoirs) on radial joints, its springers cut into the courses. No
//!   stone and no collision ever stands inside an opening's clear outline.
//! - **The break**: above a profile the stones are gone, those it crosses
//!   whole or snapped where it does, and so is every stone left without
//!   support; an arch that lost its crown falls with all it carried, and a
//!   stone left hanging too far past what still carries it snaps there.
//!   Stones come away in pieces of a size, holding on over the profile
//!   here and gone below it there.
//! - **The heap** (`heap.rs`): what fell, as stones and earth at the foot.
//! - **The core** behind the joints and the **collision** are the same
//!   courses as solid prisms, merged where nothing interrupts them, so what
//!   is drawn as gone is gone for a body too.
//!
//! Plan coordinates are the building's ((x, -z), counter-clockwise from
//! above); along a face `s` runs in metres, `y` up, `d` out of the wall
//! (0 its outer face). f64 and basic arithmetic: the same bytes everywhere.

mod heap;
mod stone;

pub use heap::{Lost, heap};

use std::collections::{BTreeMap, BTreeSet};

use glam::{DVec2, DVec3};
use og_core::form::Form;
use og_core::hash::{mix64, splitmix64};
use og_core::math::double;

use super::Mesh;
use super::support::{self, Bed, Stone};

/// How stones are cut and laid, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Masonry {
    /// A course's height and a stone's length, about.
    pub course: f64,
    pub length: f64,
    /// How far heights and lengths stray from those, 0 to 1.
    pub vary: f64,
    /// A stone's depth into the wall; a wall no thicker than two is laid
    /// one stone deep.
    pub bed: f64,
    /// The gap between two stones, and how far the mortar stands behind
    /// their faces.
    pub joint: f64,
    pub recess: f64,
    /// The width of a stone's eased edge.
    pub ease: f64,
    /// The most a stone's face stands in from the wall's.
    pub rough: f64,
    /// How deep a stone's faces dip and its edges waver; 0 leaves them flat.
    pub relief: f64,
    /// The chance a stone's corner has broken off, and the most it lost.
    pub chip: f64,
    pub chip_size: f64,
    /// The chance a stone the break crosses snaps there, 0 to 1; else it is
    /// gone or stands whole.
    pub snap: f64,
    /// The size of the pieces a wall breaks away in, in metres: over about
    /// that much of it, courses hold on together past the break's profile
    /// or are gone together below it, by up to as much. 0: every stone by
    /// itself.
    pub bite: f64,
    /// How much darker than the lightest the darkest stone is, 0 to 1 (its
    /// vertex colours, linear, for its material to multiply).
    pub tone: f64,
    /// How far apart in warmth two stones may be, 0 to 1: the share of red
    /// one gains and of blue it loses over the other.
    pub hue: f64,
    /// The most a stone's texture, its bedding, leans off level either way,
    /// in degrees.
    pub turn: f64,
    /// The style's shape language, for what is drawn: a stone rounder and
    /// plainer than these numbers say. Where stones lie, and what is solid,
    /// stays as they say.
    pub form: Form,
}

impl Masonry {
    pub fn check(&self) -> Result<(), String> {
        for (name, v) in [
            ("course", self.course),
            ("length", self.length),
            ("bed", self.bed),
        ] {
            if !(v.is_finite() && v >= 0.02) {
                return Err(format!("masonry: {name} is 0.02 m or more, not {v}"));
            }
        }
        for (name, v) in [
            ("vary", self.vary),
            ("chip", self.chip),
            ("snap", self.snap),
            ("tone", self.tone),
            ("hue", self.hue),
        ] {
            if !(0.0..=1.0).contains(&v) {
                return Err(format!("masonry: {name} is 0 to 1, not {v}"));
            }
        }
        if !(0.0..=90.0).contains(&self.turn) {
            return Err(format!(
                "masonry: turn is 0 to 90 degrees, not {}",
                self.turn
            ));
        }
        if !(self.bite.is_finite() && self.bite >= 0.0) {
            return Err(format!("masonry: bite is 0 or more, not {}", self.bite));
        }
        let small = self.course.min(self.length).min(self.bed);
        for (name, v) in [
            ("joint", self.joint),
            ("recess", self.recess),
            ("ease", self.ease),
            ("rough", self.rough),
            ("relief", self.relief),
            ("chipSize", self.chip_size),
        ] {
            if !(0.0..=0.4 * small).contains(&v) {
                return Err(format!(
                    "masonry: {name} is 0 to 0.4 of the smallest of course, length and bed ({small} m), not {v}"
                ));
            }
        }
        Ok(())
    }

    /// These stones as their form draws them in a wall of `thickness`.
    fn drawn(&self, thickness: f64) -> Masonry {
        let Form { roundness, .. } = self.form;
        if self.form.is_life() {
            return *self;
        }
        let small = self.course.min(self.length).min(self.bed);
        let ease = self.ease.max(0.38 * small * roundness);
        Masonry {
            ease,
            // The mortar lies under the round of their edges.
            recess: self.recess.max((0.8 * ease).min(0.2 * thickness)),
            // One stands out past the next.
            rough: self.form.push(self.rough, 0.25 * small),
            // Flat faces: all the detail a stone has, and most of its
            // triangles.
            relief: if self.form.simplicity > 0.0 {
                0.0
            } else {
                self.relief
            },
            chip: self.chip * (1.0 - self.form.simplicity),
            tone: self.tone.max(0.5 * self.form.simplicity),
            ..*self
        }
    }
}

/// An opening through a face: its clear outline and what carries the wall
/// over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub s: [f64; 2],
    /// Its bottom and its crown; a crown at the wall's top or over it opens
    /// to the sky (a crenel).
    pub y: [f64; 2],
    /// How far its head's arc rises to the crown: 0 a flat head, half the
    /// width a half circle.
    pub rise: f64,
    /// The arc's or the lintel's depth over the opening.
    pub ring: f64,
}

/// One wall face, from its first point to its last (a closed one back to
/// its first), its outside on the right.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub points: Vec<DVec2>,
    pub closed: bool,
    /// The outer normal of the wall it meets at each end in a corner.
    pub corners: [Option<DVec2>; 2],
    pub cuts: Vec<Cut>,
    /// Where it has broken off: heights at distances along it, ascending;
    /// empty, it stands whole.
    pub broken: Vec<DVec2>,
}

/// What a wall is made of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid {
    pub stones: Mesh,
    /// What its stones' broken corners lay bare.
    pub breaks: Mesh,
    pub core: Mesh,
    /// Its solid outline (positions and indices).
    pub collision: Mesh,
    /// The stones it lost, for [`heap`]; its own face's, never joined.
    pub lost: Vec<Lost>,
}

impl Laid {
    /// Joins `other`'s meshes to it.
    pub fn append(&mut self, other: &Laid) {
        for (a, b) in [
            (&mut self.stones, &other.stones),
            (&mut self.breaks, &other.breaks),
            (&mut self.core, &other.core),
            (&mut self.collision, &other.collision),
        ] {
            let first = a.positions.len() as u32;
            a.positions.extend(&b.positions);
            a.normals.extend(&b.normals);
            a.uvs.extend(&b.uvs);
            a.colors.extend(&b.colors);
            a.indices.extend(b.indices.iter().map(|i| first + i));
        }
    }
}

/// Splits a ring (counter-clockwise from above) into faces at the corners
/// that turn by `sharp` radians or more; a ring without one is one closed
/// face. Each face comes with the first of the ring's edges it holds.
pub fn faces(ring: &[DVec2], sharp: f64) -> Vec<(usize, Face)> {
    let n = ring.len();
    let e = |i: usize| (ring[(i + 1) % n] - ring[i % n]).normalize_or_zero();
    let turn = |i: usize| {
        let (a, b) = (e((i + n - 1) % n), e(i));
        double::atan2(a.perp_dot(b), a.dot(b)).abs()
    };
    let corners: Vec<usize> = (0..n).filter(|&i| turn(i) >= sharp).collect();
    let whole = |points, closed, corners| Face {
        points,
        closed,
        corners,
        cuts: Vec::new(),
        broken: Vec::new(),
    };
    if corners.is_empty() {
        return vec![(0, whole(ring.to_vec(), true, [None, None]))];
    }
    (0..corners.len())
        .map(|k| {
            let a = corners[k];
            let b = corners[(k + 1) % corners.len()];
            let len = if b > a { b - a } else { b + n - a };
            let points = (0..=len).map(|j| ring[(a + j) % n]).collect();
            let before = -e((a + n - 1) % n).perp();
            let after = -e(b).perp();
            (a, whole(points, false, [Some(before), Some(after)]))
        })
        .collect()
}

/// A face's plan: distances along it to points beside it.
struct Path {
    points: Vec<DVec2>,
    /// The distance to each point.
    s: Vec<f64>,
    /// What moves each point one metre out of the wall.
    out: Vec<DVec2>,
    closed: bool,
}

impl Path {
    /// `ends`: the normals to mitre the ends with.
    fn new(f: &Face, ends: [Option<DVec2>; 2]) -> Result<Path, String> {
        let mut points = f.points.clone();
        if f.closed {
            points.push(points[0]);
        }
        let n = points.len();
        if n < 2 {
            return Err("masonry: a face has two points or more".into());
        }
        let mut s = vec![0.0];
        let mut normals = Vec::with_capacity(n - 1);
        for w in points.windows(2) {
            let e = w[1] - w[0];
            let len = e.length();
            if !(len.is_finite() && len > 1e-6) {
                return Err("masonry: a face's points are finite and apart".into());
            }
            s.push(s[s.len() - 1] + len);
            normals.push(-(e / len).perp());
        }
        let mitre = |a: DVec2, b: DVec2| (a + b) / (1.0 + a.dot(b)).max(0.2);
        let last = normals.len() - 1;
        let out = (0..n)
            .map(|i| match i {
                0 if f.closed => mitre(normals[last], normals[0]),
                0 => ends[0].map_or(normals[0], |b| mitre(normals[0], b)),
                i if i == n - 1 && f.closed => mitre(normals[last], normals[0]),
                i if i == n - 1 => ends[1].map_or(normals[last], |b| mitre(normals[last], b)),
                i => mitre(normals[i - 1], normals[i]),
            })
            .collect();
        Ok(Path {
            points,
            s,
            out,
            closed: f.closed,
        })
    }

    /// The same wall with the sides of each of `cuts` going through its
    /// `thickness` side by side, however it bends there: an opening is as
    /// wide inside as out. What stands beside one makes room for it.
    fn squared(self, cuts: &[Cut], thickness: f64) -> Result<Path, String> {
        let len = self.length();
        let turns: &[f64] = if self.closed {
            &[-1.0, 0.0, 1.0]
        } else {
            &[0.0]
        };
        // Where a line into the wall at `s`, square to `e`, comes out: how
        // far along the wall that is.
        let through = |s: f64, e: DVec2| -> Option<f64> {
            let from = self.at(s, 0.0);
            let mut near: Option<f64> = None;
            for i in 0..self.s.len() - 1 {
                let [a, b] = [i, i + 1].map(|i| self.points[i] - self.out[i] * thickness - from);
                let (p, q) = (a.dot(e), b.dot(e));
                if p * q > 0.0 || (p - q).abs() < 1e-12 {
                    continue;
                }
                let t = p / (p - q);
                if (a + (b - a) * t).dot(e.perp()) <= 0.0 {
                    continue;
                }
                let at = self.s[i] + (self.s[i + 1] - self.s[i]) * t;
                for k in turns {
                    let at = at + k * len;
                    if near.is_none_or(|n| (at - s).abs() < (n - s).abs()) {
                        near = Some(at);
                    }
                }
            }
            near
        };
        struct Side {
            s: f64,
            way: f64,
            shift: f64,
            over: f64,
        }
        let mut sides: Vec<Side> = Vec::new();
        let mut ways: Vec<([f64; 2], DVec2)> = Vec::new();
        for (i, c) in cuts.iter().enumerate() {
            let e = (self.at(c.s[1], 0.0) - self.at(c.s[0], 0.0)).normalize_or_zero();
            let mut own = Vec::new();
            for (s, way) in [(c.s[0], -1.0), (c.s[1], 1.0)] {
                let to = through(s, e).ok_or_else(|| {
                    format!(
                        "masonry: an opening from {:.3} to {:.3} m is wider than the space inside its wall",
                        c.s[0], c.s[1]
                    )
                })?;
                // Half way to the next opening, or to the wall's end.
                let mut room = match (self.closed, way > 0.0) {
                    (true, _) => (len - (c.s[1] - c.s[0])) / 2.0,
                    (false, true) => len - s,
                    (false, false) => s,
                };
                for (_, o) in cuts.iter().enumerate().filter(|(j, _)| *j != i) {
                    for k in turns {
                        let gap = way * (o.s[usize::from(way < 0.0)] + k * len - s);
                        if gap >= 0.0 {
                            room = room.min(gap / 2.0);
                        }
                    }
                }
                let shift = to - s;
                let over = (2.0 * shift.abs()).min(room);
                if shift.abs() > 1e-9 && shift.abs() > 0.8 * over {
                    return Err(format!(
                        "masonry: an opening from {:.3} to {:.3} m leaves no wall beside it inside",
                        c.s[0], c.s[1]
                    ));
                }
                own.push(Side {
                    s,
                    way,
                    shift,
                    over,
                });
            }
            if own.iter().any(|o| o.shift.abs() > 1e-9) {
                ways.push((c.s, e));
                sides.extend(own);
            }
        }
        if ways.is_empty() {
            return Ok(self);
        }
        // Where the wall at `s` comes out inside.
        let inner = |s: f64| -> DVec2 {
            for k in turns {
                let s = s + k * len;
                for (c, e) in &ways {
                    if s >= c[0] - 1e-9
                        && s <= c[1] + 1e-9
                        && let Some(to) = through(s, *e)
                    {
                        return self.at(to, -thickness);
                    }
                }
                for o in &sides {
                    let past = (s - o.s) * o.way;
                    if past > 0.0 && past < o.over {
                        return self.at(s + o.shift * (1.0 - past / o.over), -thickness);
                    }
                }
            }
            // An end's own, not its other side's.
            if !self.closed && s >= len {
                let last = self.points.len() - 1;
                return self.points[last] - self.out[last] * thickness;
            }
            self.at(s, -thickness)
        };
        let mut s = self.s.clone();
        for (c, _) in &ways {
            for &x in c {
                let x = if self.closed {
                    x - (x / len).floor() * len
                } else {
                    x
                };
                if s.iter().all(|v| (v - x).abs() > 1e-6) {
                    s.push(x);
                }
            }
        }
        s.sort_by(f64::total_cmp);
        let last = s.len() - 1;
        let points: Vec<DVec2> = (s.iter().enumerate())
            .map(|(i, &x)| match i {
                i if i == last => self.points[self.points.len() - 1],
                _ => self.at(x, 0.0),
            })
            .collect();
        let out = (s.iter().zip(&points))
            .map(|(&x, p)| (*p - inner(x)) / thickness)
            .collect();
        Ok(Path {
            points,
            s,
            out,
            closed: self.closed,
        })
    }

    fn length(&self) -> f64 {
        self.s[self.s.len() - 1]
    }

    /// The plan point `d` out of the wall at `s`; a closed face goes round,
    /// an open one runs on straight past its ends.
    fn at(&self, s: f64, d: f64) -> DVec2 {
        let len = self.length();
        let s = if self.closed {
            s - (s / len).floor() * len
        } else {
            s
        };
        let last = self.s.len() - 2;
        let i = self
            .s
            .partition_point(|&x| x <= s)
            .saturating_sub(1)
            .min(last);
        let t = (s - self.s[i]) / (self.s[i + 1] - self.s[i]);
        let a = self.points[i] + self.out[i] * d;
        let b = self.points[i + 1] + self.out[i + 1] * d;
        a + (b - a) * t
    }

    /// The bends strictly between `a` and `b`, as distances in their range.
    fn bends(&self, a: f64, b: f64) -> Vec<f64> {
        let len = self.length();
        let turns: &[f64] = if self.closed {
            &self.s[..self.s.len() - 1]
        } else {
            &self.s[1..self.s.len() - 1]
        };
        let mut out = Vec::new();
        let rounds = if self.closed { -1..=2 } else { 0..=0 };
        for k in rounds {
            out.extend(
                turns
                    .iter()
                    .map(|t| t + f64::from(k) * len)
                    .filter(|t| *t > a + 1e-6 && *t < b - 1e-6),
            );
        }
        out
    }
}

/// An arc over an opening, about its own middle.
#[derive(Clone, Copy)]
struct Arc {
    mid: f64,
    /// Its centre's height, its inner radius and half the angle it spans.
    centre: f64,
    radius: f64,
    half: f64,
    ring: f64,
}

/// A cut read once: its head and whether anything still carries it.
#[derive(Clone, Copy)]
struct Hole {
    cut: Cut,
    arc: Option<Arc>,
    /// Where the clear outline's sides end.
    spring: f64,
    /// Nothing over it: open to the sky, or its head fell.
    open: bool,
}

impl Hole {
    fn of(c: &Cut, top: f64) -> Result<Hole, String> {
        let w = c.s[1] - c.s[0];
        let h = c.y[1] - c.y[0];
        if !(w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite()) {
            return Err("masonry: an opening has a width and a height".into());
        }
        if !(0.0..=w / 2.0 + 1e-9).contains(&c.rise) || c.rise > h + 1e-9 {
            return Err(format!(
                "masonry: an opening {w:.3} × {h:.3} m has a rise of 0 to half its width and no more than its height, not {}",
                c.rise
            ));
        }
        let open = c.y[1] >= top - 1e-9;
        if !open && !(c.ring.is_finite() && c.ring >= 0.02) {
            return Err(format!(
                "masonry: an opening's ring is 0.02 m or more, not {}",
                c.ring
            ));
        }
        let arc = (c.rise > 1e-6 && !open).then(|| {
            let radius = (w * w / 4.0 + c.rise * c.rise) / (2.0 * c.rise);
            Arc {
                mid: (c.s[0] + c.s[1]) / 2.0,
                centre: c.y[1] - radius,
                radius,
                half: double::atan2(w / 2.0, radius - c.rise),
                ring: c.ring,
            }
        });
        Ok(Hole {
            cut: *c,
            arc,
            spring: if arc.is_some() {
                c.y[1] - c.rise
            } else {
                c.y[1]
            },
            open,
        })
    }

    /// The heights its courses keep to.
    fn levels(&self) -> Vec<f64> {
        let mut v = vec![self.cut.y[0]];
        if self.open {
            return v;
        }
        v.push(self.spring);
        match self.arc {
            Some(a) => v.extend([
                a.centre + double::cos(a.half) * (a.radius + a.ring),
                a.centre + a.radius + a.ring,
            ]),
            None => v.push(self.cut.y[1] + self.cut.ring),
        }
        v
    }

    /// Half the width the wall's courses keep clear of at the bottom and
    /// the top of a course, and whether that edge is an arc's back.
    fn clear(&self, y: [f64; 2]) -> Option<([f64; 2], bool)> {
        let half = (self.cut.s[1] - self.cut.s[0]) / 2.0;
        let mid = (y[0] + y[1]) / 2.0;
        if mid <= self.cut.y[0] {
            return None;
        }
        if self.open || mid <= self.spring {
            return Some(([half; 2], false));
        }
        let Some(a) = self.arc else {
            // A lintel bears on the wall as far as it is deep.
            return (mid < self.cut.y[1] + self.cut.ring)
                .then_some(([half + self.cut.ring; 2], false));
        };
        let outer = a.radius + a.ring;
        let shoulder = a.centre + double::cos(a.half) * outer;
        if mid <= shoulder {
            // The springer's seat, square to the arc.
            let slope = double::tan(a.half);
            return Some((y.map(|v| half + (v - self.spring) * slope), false));
        }
        if mid >= a.centre + outer {
            return None;
        }
        Some((
            y.map(|v| {
                let up = v - a.centre;
                (outer * outer - up * up).max(0.0).sqrt()
            }),
            true,
        ))
    }

    fn mid(&self) -> f64 {
        (self.cut.s[0] + self.cut.s[1]) / 2.0
    }

    /// Its head's top.
    fn crown(&self) -> f64 {
        self.cut.y[1] + self.cut.ring
    }
}

/// What a course's stretch of wall ends against.
#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    /// Another stone.
    Joint,
    /// An opening's side: a face to be seen.
    Side,
    /// An arc's back, the course cut to it.
    Back,
    /// A corner, this wall's stone running to the other's face or stopping
    /// behind its stone.
    Corner(bool),
    /// The wall's own end or a break.
    Free,
}

/// A stretch of a course: its ends at the course's bottom and top.
#[derive(Clone, Copy, Debug)]
struct Span {
    lo: [f64; 2],
    hi: [f64; 2],
    ends: [End; 2],
    /// The depths it fills: the wall's whole thickness, or one leaf's half
    /// where the wall is broken.
    d: [f64; 2],
}

/// A stone in its face: a convex outline (counter-clockwise in `s`, `y`)
/// from depth `d[0]` out to `d[1]`.
struct Block {
    outline: Vec<DVec2>,
    d: [f64; 2],
    /// Which of its ends show: the one into the wall's inside, the one out.
    shown: [bool; 2],
    ends: [End; 2],
    /// Stands at a break: its corners are gone sooner.
    torn: bool,
    /// Which of its ends along the wall have snapped off.
    snapped: [bool; 2],
    seed: u64,
}

fn unit(seed: u64) -> f64 {
    (splitmix64(seed) >> 11) as f64 / (1u64 << 53) as f64
}

/// `poly` cut to the side of the line through `p` that `n` points to.
fn clip(poly: &[DVec2], p: DVec2, n: DVec2) -> Vec<DVec2> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (da, db) = ((a - p).dot(n), (b - p).dot(n));
        if da >= 0.0 {
            out.push(a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            out.push(a + (b - a) * (da / (da - db)));
        }
    }
    out.dedup_by(|a, b| a.distance(*b) < 1e-6);
    while out.len() > 1 && out[0].distance(out[out.len() - 1]) < 1e-6 {
        out.pop();
    }
    out
}

fn area(poly: &[DVec2]) -> f64 {
    (0..poly.len())
        .map(|i| poly[i].perp_dot(poly[(i + 1) % poly.len()]))
        .sum::<f64>()
        / 2.0
}

/// `q` without edges under `least`, each drawn together at its middle: a
/// stone has no edge too short to ease.
fn tidy(mut q: Vec<DVec2>, least: f64) -> Vec<DVec2> {
    while q.len() > 3 {
        let n = q.len();
        let Some(i) = (0..n).find(|&i| q[i].distance(q[(i + 1) % n]) < least) else {
            break;
        };
        q[i] = (q[i] + q[(i + 1) % n]) / 2.0;
        q.remove((i + 1) % n);
    }
    q
}

/// The outline between two ends of a course, `gap` off its bottom and top
/// and `off` in from each end.
fn outline(
    y: [f64; 2],
    lo: [f64; 2],
    hi: [f64; 2],
    gap: [f64; 2],
    off: [f64; 2],
    tips: bool,
) -> Vec<DVec2> {
    let (a, b) = (lo[0].min(lo[1]), hi[0].max(hi[1]));
    if b <= a {
        return Vec::new();
    }
    let (y0, y1) = (y[0] + gap[0], y[1] - gap[1]);
    let mut q = vec![
        DVec2::new(a, y0),
        DVec2::new(b, y0),
        DVec2::new(b, y1),
        DVec2::new(a, y1),
    ];
    for (e, side, o) in [(lo, 1.0, off[0]), (hi, -1.0, off[1])] {
        let p = DVec2::new(e[0], y[0]);
        let up = (DVec2::new(e[1], y[1]) - p).normalize();
        let n = DVec2::new(up.y, -up.x) * side;
        q = clip(&q, p + n * o, n);
        if q.len() < 3 {
            return Vec::new();
        }
        // A tip too thin to be stone is mortar.
        let run = e[1] - e[0];
        if !tips && run.abs() > 0.8 * (y[1] - y[0]) {
            let thin = if run * side < 0.0 { 0.65 } else { 0.35 };
            let at = DVec2::new(e[0] + run * thin, 0.0);
            q = clip(&q, at, DVec2::X * side);
            if q.len() < 3 {
                return Vec::new();
            }
        }
    }
    q
}

/// The courses every face of a wall shares, so they meet at its corners:
/// between `y`, breaking at every opening's sill, springing and crown.
pub fn courses(faces: &[Face], y: [f64; 2], m: &Masonry, seed: u64) -> Result<Vec<f64>, String> {
    m.check()?;
    if !(y[0].is_finite() && y[1].is_finite() && y[1] > y[0]) {
        return Err("masonry: a wall has a height".into());
    }
    let mut levels = vec![y[0], y[1]];
    for c in faces.iter().flat_map(|f| &f.cuts) {
        levels.extend(Hole::of(c, y[1])?.levels());
    }
    levels.retain(|v| (y[0]..=y[1]).contains(v));
    levels.sort_by(f64::total_cmp);
    levels.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    let mut out = vec![y[0]];
    for (k, w) in levels.windows(2).enumerate() {
        let n = ((w[1] - w[0]) / m.course).round().clamp(1.0, 4096.0) as usize;
        let shares: Vec<f64> = (0..n)
            .map(|i| 1.0 + m.vary * 0.6 * (unit(mix64(seed ^ (k as u64) << 32 ^ i as u64)) - 0.5))
            .collect();
        let sum: f64 = shares.iter().sum();
        let mut at = 0.0;
        for (i, s) in shares.iter().enumerate() {
            at += s;
            out.push(if i + 1 == n {
                w[1]
            } else {
                w[0] + (w[1] - w[0]) * at / sum
            });
        }
    }
    Ok(out)
}

/// The height a face still stands to at `s` (`round` metres round it).
fn profile(broken: &[DVec2], s: f64, round: Option<f64>) -> f64 {
    if broken.is_empty() {
        return f64::INFINITY;
    }
    let s = round.map_or(s, |l| s - (s / l).floor() * l);
    let i = broken.partition_point(|p| p.x <= s);
    match (i.checked_sub(1).map(|k| broken[k]), broken.get(i)) {
        (Some(a), Some(b)) => a.y + (b.y - a.y) * (s - a.x) / (b.x - a.x),
        (Some(a), None) => a.y,
        (None, Some(b)) => b.y,
        (None, None) => f64::INFINITY,
    }
}

/// How much of `[a, b]` the stretches `on` cover.
fn covered(on: &[[f64; 2]], a: f64, b: f64, round: Option<f64>) -> f64 {
    let shifts: &[f64] = if round.is_some() {
        &[-1.0, 0.0, 1.0]
    } else {
        &[0.0]
    };
    let l = round.unwrap_or(0.0);
    on.iter()
        .flat_map(|o| shifts.iter().map(move |k| [o[0] + k * l, o[1] + k * l]))
        .map(|o| (o[1].min(b) - o[0].max(a)).max(0.0))
        .sum()
}

/// The joints that split `span` into stones about `length` long, off the
/// joints of the course below by a fifth of one where there is room.
fn joints(span: &Span, m: &Masonry, below: &[f64], seed: u64) -> Vec<f64> {
    let (a, b) = (span.lo[0].max(span.lo[1]), span.hi[0].min(span.hi[1]));
    let len = b - a;
    let n = (len / m.length).round().clamp(1.0, 65_536.0) as usize;
    if n == 1 || len <= 0.0 {
        return Vec::new();
    }
    let shares: Vec<f64> = (0..n)
        .map(|i| 1.0 + m.vary * (unit(mix64(seed ^ i as u64)) - 0.5))
        .collect();
    let sum: f64 = shares.iter().sum();
    let mut at = 0.0;
    let mut out: Vec<f64> = Vec::with_capacity(n - 1);
    let (apart, least) = (0.2 * m.length, 0.35 * m.length);
    for (i, s) in shares[..n - 1].iter().enumerate() {
        at += s;
        let mut x = a + len * at / sum;
        let from = out.last().copied().unwrap_or(a) + least;
        let to = b - least * (n - 1 - i) as f64;
        if let Some(j) = below
            .iter()
            .copied()
            .filter(|j| (j - x).abs() < apart)
            .min_by(|p, q| (p - x).abs().total_cmp(&(q - x).abs()))
        {
            let (left, right) = (j - apart, j + apart);
            let near = if x < j { [left, right] } else { [right, left] };
            if let Some(v) = near.into_iter().find(|v| *v > from && *v < to) {
                x = v;
            }
        }
        out.push(x.clamp(from.min(to), to.max(from)));
    }
    out
}

/// Lays `f`, `thickness` thick, in the courses at `levels` (from
/// [`courses`]).
pub fn lay(
    f: &Face,
    thickness: f64,
    levels: &[f64],
    m: &Masonry,
    seed: u64,
) -> Result<Laid, String> {
    m.check()?;
    if !(thickness.is_finite() && thickness > 2.0 * m.recess && thickness > 0.0) {
        return Err(format!(
            "masonry: a wall is thicker than both its joints' recesses, not {thickness} m"
        ));
    }
    if levels.len() < 2 {
        return Err("masonry: a wall has a course or more".into());
    }
    let drawn = m.drawn(thickness);
    let plain = Path::new(f, [None, None])?.squared(&f.cuts, thickness)?;
    let mitred = Path::new(f, f.corners)?;
    let length = plain.length();
    let round = f.closed.then_some(length);
    let top = levels[levels.len() - 1];
    if f.broken.windows(2).any(|w| w[1].x <= w[0].x) || f.broken.iter().any(|p| !p.is_finite()) {
        return Err("masonry: a break's points are finite, their distances ascending".into());
    }

    let mut holes = Vec::with_capacity(f.cuts.len());
    for c in &f.cuts {
        let h = Hole::of(c, top)?;
        let reach = if h.open || h.arc.is_some() {
            0.0
        } else {
            c.ring
        };
        if !f.closed && (c.s[0] - reach < 0.0 || c.s[1] + reach > length) {
            return Err(format!(
                "masonry: an opening from {:.3} to {:.3} m (its head bearing {reach:.3} m) leaves its wall, {length:.3} m long",
                c.s[0], c.s[1]
            ));
        }
        holes.push(h);
    }
    holes.sort_by(|a, b| a.cut.s[0].total_cmp(&b.cut.s[0]));

    // One stone deep, or two leaves over a core.
    let solid = thickness <= 2.0 * m.bed + 0.05;
    let lap = if solid { thickness } else { m.bed };
    // Where the inner leaf's corners stand along the outer face.
    let inner = |end: usize| -> f64 {
        let Some(other) = f.corners[end] else {
            return if end == 0 { 0.0 } else { length };
        };
        let last = plain.points.len() - 1;
        let (p, q, i) = if end == 0 {
            (plain.points[0], plain.points[1], 0)
        } else {
            (plain.points[last - 1], plain.points[last], last)
        };
        let e = (q - p).normalize();
        let n = -e.perp();
        let mitre = (n + other) / (1.0 + n.dot(other)).max(0.2);
        plain.s[i] - thickness * mitre.dot(e)
    };
    let inner = [inner(0), inner(1)];
    let convex = |end: usize| {
        let (a, b) = (inner[end], if end == 0 { 0.0 } else { length });
        f.corners[end].is_some() && if end == 0 { a > b } else { a < b }
    };

    // A broken wall is laid twice: whole, to find what falls of it, then
    // without that.
    let mut ruin = Ruin::default();
    let mut lost = Vec::new();
    let mut weigh = !f.broken.is_empty();
    let (blocks, standing) = loop {
        let mut cells: Vec<Cell> = Vec::new();
        let mut blocks: Vec<Block> = Vec::new();
        // Each course's standing stretches: the core and the collision.
        let mut standing: Vec<Vec<Span>> = Vec::with_capacity(levels.len() - 1);
        let mut below: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
        // From a course and a half under its lowest break a thick wall's two
        // leaves are gone or stand each by itself.
        let ragged = if solid || f.broken.is_empty() {
            f64::INFINITY
        } else {
            let low = f.broken.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
            // An arch it reaches may fall down to its springers.
            let spring = holes
                .iter()
                .filter(|h| !h.open && h.crown() > low)
                .map(|h| h.spring);
            spring.fold(low, f64::min) - 1.5 * m.course
        };
        for (row, w) in levels.windows(2).enumerate() {
            let y = [w[0], w[1]];
            let rs = mix64(seed ^ (row as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
            let odd = row % 2 == 1;
            // The openings this course meets, then the stretches between.
            let clears: Vec<([f64; 2], [f64; 2], End)> = holes
                .iter()
                .filter_map(|h| {
                    let (half, back) = h.clear(y)?;
                    let mid = (h.cut.s[0] + h.cut.s[1]) / 2.0;
                    Some((
                        half.map(|x| mid - x),
                        half.map(|x| mid + x),
                        if back { End::Back } else { End::Side },
                    ))
                })
                .collect();
            let mut spans: Vec<Span> = Vec::new();
            let start = |end: usize, long: bool| -> ([f64; 2], End) {
                let at = if end == 0 { 0.0 } else { length };
                if !convex(end) {
                    return ([at; 2], End::Free);
                }
                let back = if long { 0.0 } else { lap + m.joint };
                let s = if end == 0 { at + back } else { at - back };
                ([s; 2], End::Corner(long))
            };
            if let (true, Some(first)) = (f.closed, clears.first()) {
                for i in 0..clears.len() {
                    let (_, lo, a) = clears[i];
                    let (hi, b) = clears
                        .get(i + 1)
                        .map_or((first.0.map(|s| s + length), first.2), |c| (c.0, c.2));
                    spans.push(Span {
                        lo,
                        hi,
                        ends: [a, b],
                        d: [-thickness, 0.0],
                    });
                }
            } else if f.closed {
                let at = unit(rs ^ 0x51) * m.length;
                spans.push(Span {
                    lo: [at; 2],
                    hi: [at + length; 2],
                    ends: [End::Joint; 2],
                    d: [-thickness, 0.0],
                });
            } else {
                let (mut lo, mut a) = start(0, odd);
                for c in &clears {
                    spans.push(Span {
                        lo,
                        hi: c.0,
                        ends: [a, c.2],
                        d: [-thickness, 0.0],
                    });
                    (lo, a) = (c.1, c.2);
                }
                let (hi, b) = start(1, !odd);
                spans.push(Span {
                    lo,
                    hi,
                    ends: [a, b],
                    d: [-thickness, 0.0],
                });
            }
            let overlap = spans
                .iter()
                .any(|s| s.hi[0] < s.lo[0] - 1e-6 && s.hi[1] < s.lo[1] - 1e-6);
            if overlap {
                return Err(format!(
                    "masonry: two openings (with their heads), or one and a corner, overlap between {:.3} and {:.3} m up",
                    y[0], y[1]
                ));
            }

            let mut laid_joints = [Vec::new(), Vec::new()];
            let mut stood: Vec<Span> = Vec::new();
            let split = y[1] > ragged;
            // Behind a corner's stones the core runs on to the mitre.
            let to_mitre = |part: &Span, d: [f64; 2]| {
                let end = |e: usize, at: [f64; 2]| {
                    let to = if e == 0 { 0.0 } else { length };
                    if matches!(part.ends[e], End::Corner(_))
                        || (part.ends[e] == End::Joint && f.corners[e].is_some())
                    {
                        return [to; 2];
                    }
                    at
                };
                Span {
                    lo: end(0, part.lo),
                    hi: end(1, part.hi),
                    ends: part.ends,
                    d,
                }
            };
            // From corner to corner of the inner face.
            let within = |part: &Span, span: &Span| {
                let mut inside = *part;
                for e in 0..2 {
                    let at = |s: &Span| if e == 0 { s.lo } else { s.hi };
                    if f.corners[e].is_some()
                        && matches!(part.ends[e], End::Corner(_) | End::Free)
                        && at(part) == at(span)
                    {
                        *(if e == 0 {
                            &mut inside.lo
                        } else {
                            &mut inside.hi
                        }) = [inner[e]; 2];
                        inside.ends[e] = End::Joint;
                    }
                }
                inside
            };
            for (si, span) in spans.iter().enumerate() {
                let ss = mix64(rs ^ (si as u64 + 7).wrapping_mul(0xd1b5_4a32_d192_ed03));
                let js = joints(span, m, &below[0], ss);
                laid_joints[0].extend(&js);
                let edge = |i: usize| edge(span, &js, i);
                if weigh {
                    let n = js.len() + 1;
                    cells.extend((0..n).map(|k| Cell {
                        id: [row, si, 0, k],
                        y,
                        lo: self::edge(span, &js, k),
                        hi: self::edge(span, &js, k + 1),
                        d: if split {
                            [-thickness / 2.0, 0.0]
                        } else {
                            span.d
                        },
                        corner: [si == 0 && k == 0, si + 1 == spans.len() && k + 1 == n],
                    }));
                }
                let outer = |k: usize| ruin.shape(span, &js, [row, si, 0, k]);
                for (from, to) in runs(&ruin, [row, si, 0], js.len() + 1) {
                    let part = Span {
                        lo: outer(from).lo,
                        hi: outer(to - 1).hi,
                        ends: [
                            if from == 0 && !outer(from).snapped[0] {
                                span.ends[0]
                            } else {
                                End::Free
                            },
                            if to == js.len() + 1 && !outer(to - 1).snapped[1] {
                                span.ends[1]
                            } else {
                                End::Free
                            },
                        ],
                        d: span.d,
                    };
                    let half = [-thickness / 2.0, 0.0];
                    let body = to_mitre(&part, if split { half } else { span.d });
                    stood.push(body);
                    // The outer leaf.
                    let mut inside = part;
                    for k in from..to {
                        let ends = [
                            if k == from { part.ends[0] } else { End::Joint },
                            if k + 1 == to {
                                part.ends[1]
                            } else {
                                End::Joint
                            },
                        ];
                        let torn = ends.contains(&End::Free) && !f.broken.is_empty();
                        let jamb = ends.contains(&End::Side);
                        let corner = ends.iter().any(|e| matches!(e, End::Corner(_)));
                        let through = solid || (jamb && odd && !corner && !split);
                        let depth = if through {
                            thickness
                        } else if jamb && !corner {
                            thickness / 2.0 - m.joint / 2.0
                        } else if corner {
                            lap
                        } else {
                            (m.bed * (0.85 + 0.3 * unit(ss ^ (k as u64) << 8 ^ 5)))
                                .min(thickness / 2.0)
                        };
                        if through && !solid {
                            if ends[0] == End::Side {
                                inside.lo = edge(k + 1);
                                inside.ends[0] = End::Joint;
                            }
                            if ends[1] == End::Side {
                                inside.hi = edge(k);
                                inside.ends[1] = End::Joint;
                            }
                        }
                        push(
                            &mut blocks,
                            m,
                            y,
                            outer(k),
                            ends,
                            [-depth, 0.0],
                            [through, true],
                            torn,
                            mix64(ss ^ (k as u64) << 8 ^ 11),
                        );
                    }
                    if !solid && !split {
                        let is = mix64(ss ^ (from as u64) << 8 ^ 13);
                        let inside = within(&inside, span);
                        let ij = joints(&inside, m, &below[1], is);
                        leaf(
                            &mut blocks,
                            m,
                            y,
                            &inside,
                            &|k| ruin.shape(&inside, &ij, [row, si, 1, k]),
                            ij.len() + 1,
                            (0, ij.len() + 1),
                            thickness,
                            false,
                            is,
                        );
                        laid_joints[1].extend(ij);
                    }
                }
                if split {
                    // The inner leaf by itself.
                    let is = mix64(ss ^ 0x5bd1);
                    let inside = within(span, span);
                    let ij = joints(&inside, m, &below[1], is);
                    if weigh {
                        let n = ij.len() + 1;
                        cells.extend((0..n).map(|k| Cell {
                            id: [row, si, 1, k],
                            y,
                            lo: self::edge(&inside, &ij, k),
                            hi: self::edge(&inside, &ij, k + 1),
                            d: [-thickness, -thickness / 2.0],
                            corner: [si == 0 && k == 0, si + 1 == spans.len() && k + 1 == n],
                        }));
                    }
                    let own = |k: usize| ruin.shape(&inside, &ij, [row, si, 1, k]);
                    for (from, to) in runs(&ruin, [row, si, 1], ij.len() + 1) {
                        let part = Span {
                            lo: own(from).lo,
                            hi: own(to - 1).hi,
                            ends: [
                                if from == 0 && !own(from).snapped[0] {
                                    inside.ends[0]
                                } else {
                                    End::Free
                                },
                                if to == ij.len() + 1 && !own(to - 1).snapped[1] {
                                    inside.ends[1]
                                } else {
                                    End::Free
                                },
                            ],
                            d: [-thickness, -thickness / 2.0],
                        };
                        let body = to_mitre(&part, part.d);
                        stood.push(body);
                        leaf(
                            &mut blocks,
                            m,
                            y,
                            &inside,
                            &own,
                            ij.len() + 1,
                            (from, to),
                            thickness,
                            true,
                            is,
                        );
                    }
                    laid_joints[1].extend(ij);
                }
            }
            below = laid_joints;
            standing.push(stood);
        }

        if !weigh {
            break (blocks, standing);
        }
        (ruin, lost) = fallen(f, &plain, &mut cells, &holes, thickness, levels[0], m, seed);
        weigh = false;
    };
    let mut blocks = blocks;
    // Where a corner's mitre crosses depth `d`, along the face.
    let mitre = |end: usize, d: f64| {
        let at = if end == 0 { 0.0 } else { length };
        if f.closed {
            return if end == 0 {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            };
        }
        at + (inner[end] - at) * (-d / thickness)
    };
    let mut pads = Vec::new();
    if !f.broken.is_empty() {
        let loose = rubble(&standing, levels, m, round, &mitre, seed);
        blocks.extend(loose.0);
        pads = loose.1;
    }
    let mut out = Laid {
        lost,
        ..Laid::default()
    };
    let corner = |end: usize| {
        let last = plain.points.len() - 1;
        let (at, e) = if end == 0 {
            (
                plain.points[0],
                (plain.points[1] - plain.points[0]).normalize(),
            )
        } else {
            (
                plain.points[last],
                (plain.points[last] - plain.points[last - 1]).normalize(),
            )
        };
        (at, e, -e.perp())
    };
    for b in &blocks {
        let lo = b.outline.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
        let hi = b
            .outline
            .iter()
            .map(|p| p.x)
            .fold(f64::NEG_INFINITY, f64::max);
        let mid = (lo + hi) / 2.0;
        let place = |p: DVec2, d: f64| -> DVec3 {
            let end = usize::from(p.x > mid);
            let q = match (b.ends[end], f.corners[end]) {
                // Its end lies in the other wall's plane, square or not.
                (End::Corner(_), Some(other)) => {
                    let (at, e, n) = corner(end);
                    let sign = if end == 0 { -1.0 } else { 1.0 };
                    let s = (p.x - if end == 0 { 0.0 } else { length }) * sign;
                    at + n * d + e * ((s - d * n.dot(other)) / e.dot(other))
                }
                _ => plain.at(p.x, d),
            };
            DVec3::new(q.x, p.y, -q.y)
        };
        stone::stone(
            &mut out.stones,
            &mut out.breaks,
            b,
            &drawn,
            &plain.bends(lo, hi),
            &place,
        );
        tint(&mut out, b.seed, &drawn);
    }

    // The heads: wedges on radial joints, or a lintel, each the wall's
    // whole thickness.
    let solid_place = |p: DVec2, d: f64| -> DVec3 {
        // Only its very ends are mitred: an opening's sides stay square.
        let end = !f.closed && (p.x.abs() < 1e-9 || (p.x - length).abs() < 1e-9);
        let q = if end { &mitred } else { &plain }.at(p.x, d);
        DVec3::new(q.x, p.y, -q.y)
    };
    for (k, h) in holes.iter().enumerate().filter(|(_, h)| !h.open) {
        let hs = mix64(seed ^ (k as u64 + 1).wrapping_mul(0xa076_1d64_78bd_642f));
        let wedges = head(h, m);
        // A style's wedges still bear on each other: worn as much as the
        // wall's larger stones, they would swim in its mortar.
        let wedged = Masonry {
            ease: m.ease.max(0.4 * drawn.ease),
            rough: m.rough,
            ..drawn
        };
        let lost = |i: usize| ruin.down.contains(&[HEAD, k, 0, i]);
        for (i, wedge) in wedges.iter().enumerate().filter(|(i, _)| !lost(*i)) {
            let torn = lost(i + 1) || i.checked_sub(1).is_some_and(lost);
            let lo = wedge.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
            let hi = wedge.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
            let bends = plain.bends(lo, hi);
            stone::prism(
                &mut out.collision,
                wedge,
                [-thickness, 0.0],
                &bends,
                &solid_place,
            );
            // Its joints' mortar stands back from its underside; behind
            // its back lies the courses'.
            let core = inset(wedge, drawn.recess, true);
            if core.len() >= 3 {
                stone::prism(
                    &mut out.core,
                    &core,
                    [drawn.recess - thickness, -drawn.recess],
                    &bends,
                    &solid_place,
                );
            }
            let b = Block {
                outline: tidy(inset(wedge, m.joint / 2.0, false), 3.0 * m.ease),
                d: [-thickness, 0.0],
                shown: [true; 2],
                ends: [End::Joint; 2],
                torn,
                snapped: [false; 2],
                seed: mix64(hs ^ i as u64),
            };
            if b.outline.len() >= 3 {
                stone::stone(
                    &mut out.stones,
                    &mut out.breaks,
                    &b,
                    &wedged,
                    &bends,
                    &|p, d| {
                        let q = plain.at(p.x, d);
                        DVec3::new(q.x, p.y, -q.y)
                    },
                );
                tint(&mut out, b.seed, &drawn);
            }
        }
    }

    for (q, d) in &pads {
        let (a, b) = (q[0].x, q[1].x);
        stone::prism(&mut out.collision, q, *d, &plain.bends(a, b), &solid_place);
    }

    // The core and the collision: each stretch once, over as many courses
    // as it goes on for.
    let same = |a: &Span, b: &Span| {
        a.lo == b.lo
            && a.hi == b.hi
            && a.d == b.d
            && a.lo[0] == a.lo[1]
            && a.hi[0] == a.hi[1]
            && a.ends.map(|e| matches!(e, End::Corner(_)))
                == b.ends.map(|e| matches!(e, End::Corner(_)))
    };
    // A ring without an opening starts each course elsewhere: one stretch.
    let canon = |s: &Span| match round {
        Some(l) if s.hi[0] - s.lo[0] >= l - 1e-9 => Span {
            lo: [0.0; 2],
            hi: [l; 2],
            ..*s
        },
        _ => *s,
    };
    let standing: Vec<Vec<Span>> = standing
        .iter()
        .map(|r| r.iter().map(canon).collect())
        .collect();
    // Mortar stands behind both faces of the wall, and whole between two
    // halves of it.
    let core_depth = |d: [f64; 2]| [d[0].max(drawn.recess - thickness), d[1].min(-drawn.recess)];
    for (row, spans) in standing.iter().enumerate() {
        for s in spans {
            if row > 0 && standing[row - 1].iter().any(|b| same(b, s)) {
                continue;
            }
            let mut last = row;
            while standing
                .get(last + 1)
                .is_some_and(|r| r.iter().any(|b| same(b, s)))
            {
                last += 1;
            }
            let y = [levels[row], levels[last + 1]];
            let bends = plain.bends(s.lo[0].min(s.lo[1]), s.hi[0].max(s.hi[1]));
            // The tip along an arc's back ends with its stone once the
            // wedges that hid it have fallen.
            let tips = !(s.ends.contains(&End::Back) && ruin.down.iter().any(|d| d[0] == HEAD));
            let body = outline(y, s.lo, s.hi, [0.0; 2], [0.0; 2], tips);
            if body.len() >= 3 {
                stone::prism(&mut out.collision, &body, s.d, &bends, &solid_place);
            }
            // Mortar stands back wherever it can be seen: at an opening,
            // at a break and under open sky.
            let (a, b) = (s.lo[0].min(s.lo[1]), s.hi[0].max(s.hi[1]));
            let over = standing.get(last + 1).is_some_and(|r| {
                let on: Vec<[f64; 2]> = r
                    .iter()
                    .filter(|t| t.d[0] < s.d[1] && t.d[1] > s.d[0])
                    .map(|t| [t.lo[0], t.hi[0]])
                    .collect();
                covered(&on, a, b, round) > 0.02
            }) || holes
                .iter()
                .any(|h| !h.open && h.spring >= y[1] - 1e-6 && h.cut.s[0] < b && h.cut.s[1] > a);
            let back = |e: End| match e {
                End::Side | End::Free => drawn.recess,
                _ => 0.0,
            };
            let core = outline(
                y,
                s.lo,
                s.hi,
                [0.0, if over { 0.0 } else { drawn.recess }],
                s.ends.map(back),
                tips,
            );
            if core.len() >= 3 {
                stone::prism(&mut out.core, &core, core_depth(s.d), &bends, &solid_place);
            }
        }
    }
    if !m.form.is_life() {
        // Mortar of the stones' own colour would leave them one pale sheet.
        out.core.colors = vec![MORTAR; out.core.positions.len()];
    }
    Ok(out)
}

/// A style's mortar beside its stones' lightest.
const MORTAR: [f32; 4] = [0.5, 0.46, 0.46, 1.0];

/// Colours what the stone `seed` added to `l`: a style has three tones.
fn tint(l: &mut Laid, seed: u64, m: &Masonry) {
    let draw = |k: u64| unit(mix64(seed ^ k));
    let dark = match draw(0x71) {
        share if m.form.simplicity > 0.0 => (3.0 * share).floor() / 2.0,
        share => share,
    };
    let light = 1.0 - m.tone * dark;
    let warm = m.hue * (draw(0x72) - 0.5);
    let c = [light * (1.0 + warm), light, light * (1.0 - warm), 1.0].map(|v| v.min(1.0) as f32);
    for mesh in [&mut l.stones, &mut l.breaks] {
        mesh.colors.resize(mesh.positions.len(), c);
    }
}

/// Where joint `i` of a stretch stands, its ends counted.
fn edge(span: &Span, joints: &[f64], i: usize) -> [f64; 2] {
    match i {
        0 => span.lo,
        i if i > joints.len() => span.hi,
        i => [joints[i - 1]; 2],
    }
}

/// A stone's course, stretch, leaf and place in it; a head's wedge is
/// [`HEAD`], its opening, 0 and its place.
type Id = [usize; 4];
const HEAD: usize = usize::MAX;

/// The steepest bed a stone keeps still on: stone on stone, 35 degrees.
const FRICTION: f64 = 0.7;

/// The share of its length a stone hangs past what carries it before it
/// snaps there.
const HANG: f64 = 1.0 / 3.0;

/// A stone as it weighs: its edges at its bottom and top, its depths, and
/// whether it is the first or the last of its wall.
struct Cell {
    id: Id,
    y: [f64; 2],
    lo: [f64; 2],
    hi: [f64; 2],
    d: [f64; 2],
    corner: [bool; 2],
}

/// What a break did to a wall's stones.
#[derive(Default)]
struct Ruin {
    down: BTreeSet<Id>,
    /// The stones that snapped: at which end, and its new edge there.
    snapped: BTreeMap<Id, (usize, [f64; 2])>,
}

/// A stone's ends at its bottom and top, and which have snapped off.
#[derive(Clone, Copy)]
struct Shape {
    lo: [f64; 2],
    hi: [f64; 2],
    snapped: [bool; 2],
}

impl Ruin {
    fn shape(&self, span: &Span, joints: &[f64], id: Id) -> Shape {
        let mut out = Shape {
            lo: edge(span, joints, id[3]),
            hi: edge(span, joints, id[3] + 1),
            snapped: [false; 2],
        };
        if let Some(&(end, at)) = self.snapped.get(&id) {
            *(if end == 0 { &mut out.lo } else { &mut out.hi }) = at;
            out.snapped[end] = true;
        }
        out
    }

    fn snapped(&self, id: Id, end: usize) -> bool {
        self.snapped.get(&id).is_some_and(|s| s.0 == end)
    }
}

/// The stones the break takes or snaps, and those that then fall
/// ([`support`]).
#[allow(clippy::too_many_arguments)]
fn fallen(
    f: &Face,
    plain: &Path,
    cells: &mut [Cell],
    holes: &[Hole],
    thickness: f64,
    ground: f64,
    m: &Masonry,
    seed: u64,
) -> (Ruin, Vec<Lost>) {
    let length = plain.length();
    let round = f.closed.then_some(length);
    let shifts: &[f64] = if f.closed { &[-1.0, 0.0, 1.0] } else { &[0.0] };
    // How high the wall stands at `s`, asked at a height and a depth: the
    // profile, more or less by what held on or came away there together.
    let left = |s: f64, y: f64, d: f64| {
        let high = profile(&f.broken, s, round);
        if m.bite <= 0.0 {
            return high;
        }
        let p = plain.at(s, d);
        let p = DVec3::new(p.x, y, p.y) / m.bite;
        high + m.bite * (2.0 * stone::noise(seed ^ 0xb17e, p) - 1.0)
    };
    // A contact over `s` along the wall and `d` through it.
    let bed = |on: Option<usize>, s: [f64; 2], d: [f64; 2], slope: f64| Bed {
        on,
        corners: [[0, 0], [1, 0], [1, 1], [0, 1]]
            .map(|[i, j]| plain.at(s[i], d[j]))
            .to_vec(),
        slope,
    };
    // Where `a` meets `b`, in `a`'s distances.
    let meet = |a: [f64; 2], b: [f64; 2]| {
        shifts.iter().find_map(move |k| {
            let s = [a[0].max(b[0] + k * length), a[1].min(b[1] + k * length)];
            (s[1] - s[0] > 1e-6).then_some(s)
        })
    };
    let across = |a: [f64; 2], b: [f64; 2]| {
        let d = [a[0].max(b[0]), a[1].min(b[1])];
        (d[1] - d[0] > 1e-6).then_some(d)
    };
    let draw = |id: Id, k: u64| {
        unit(mix64(
            seed ^ k << 52
                ^ (id[0] as u64) << 40
                ^ (id[1] as u64) << 28
                ^ (id[2] as u64) << 24
                ^ id[3] as u64,
        ))
    };
    // How much farther up than the profile a stone still holds.
    let jag = |c: &Cell| 1.2 * (draw(c.id, 0) - 0.5) * (c.y[1] - c.y[0]);

    let mut snapped: BTreeMap<Id, (usize, [f64; 2])> = BTreeMap::new();
    let mut off: Vec<Lost> = Vec::new();
    // Snaps a stone at one end, its new edge there at `at`; false where what
    // would be left does not hold.
    let mut snap = |c: &mut Cell, end: usize, at: [f64; 2]| {
        let high = c.y[1] - c.y[0];
        let [lo, hi] = [c.lo, c.hi].map(|e| (e[0] + e[1]) / 2.0);
        let (kept, gone) = if end == 0 { (hi, lo) } else { (lo, hi) };
        let p = (at[0] + at[1]) / 2.0;
        let rest = |k: usize| {
            if end == 0 {
                c.hi[k] - at[k]
            } else {
                at[k] - c.lo[k]
            }
        };
        // A blade, thin for its height at either of its faces, does not.
        let blade = |d: f64| plain.at(p, d).distance(plain.at(kept, d)) < 0.6 * high;
        let other = snapped.get(&c.id).is_some_and(|s| s.0 != end);
        if other || (0..2).any(|k| rest(k) < 0.1 * high) || c.d.iter().any(|&d| blade(d)) {
            return false;
        }
        off.push(Lost {
            s: (p + gone) / 2.0,
            y: (c.y[0] + c.y[1]) / 2.0 - ground,
            size: [(gone - p).abs(), high, c.d[1] - c.d[0]],
        });
        *(if end == 0 { &mut c.lo } else { &mut c.hi }) = at;
        snapped.insert(c.id, (end, at));
        true
    };
    let cornered = |c: &Cell| (0..2).find(|&e| c.corner[e] && !f.closed && f.corners[e].is_some());

    // A stone the break crosses snaps there, leaning as the break does.
    let mut crossed: BTreeSet<Id> = BTreeSet::new();
    for c in cells.iter_mut() {
        if cornered(c).is_some() || draw(c.id, 1) >= m.snap {
            continue;
        }
        let high = c.y[1] - c.y[0];
        let y = (c.y[0] + c.y[1]) / 2.0;
        let d = (c.d[0] + c.d[1]) / 2.0;
        let stands = |s: f64| left(s, y, d) >= y - jag(c);
        let (a, b) = ((c.lo[0] + c.lo[1]) / 2.0, (c.hi[0] + c.hi[1]) / 2.0);
        let (up, gone, end) = match (stands(a), stands(b)) {
            (true, false) => (a, b, 1),
            (false, true) => (b, a, 0),
            _ => continue,
        };
        let (mut p, mut q) = (up, gone);
        for _ in 0..24 {
            let mid = (p + q) / 2.0;
            *(if stands(mid) { &mut p } else { &mut q }) = mid;
        }
        let way = if gone > up { 1.0 } else { -1.0 };
        let fall = left(p - way * 0.1, y, d) - left(p + way * 0.1, y, d);
        let lean = (0.2 * high / fall.max(1e-6)).clamp(0.15 * high, 0.4 * high);
        let at = [p + way * lean / 2.0, p - way * lean / 2.0];
        let short = |k: usize| {
            if end == 0 {
                at[k] - c.lo[k]
            } else {
                c.hi[k] - at[k]
            }
        };
        if (0..2).all(|k| short(k) >= 0.1 * high) && snap(c, end, at) {
            crossed.insert(c.id);
        }
    }
    let through = [-thickness, 0.0];
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for (i, c) in cells.iter().enumerate() {
        rows.resize(rows.len().max(c.id[0] + 1), Vec::new());
        rows[c.id[0]].push(i);
    }

    // The heads' wedges come after the courses' stones.
    let heads: Vec<(usize, &Hole, Vec<Vec<DVec2>>)> = holes
        .iter()
        .enumerate()
        .filter(|(_, h)| !h.open)
        .map(|(k, h)| (k, h, head(h, m)))
        .collect();
    let mut first = Vec::with_capacity(heads.len());
    let mut next = cells.len();
    for (_, _, w) in &heads {
        first.push(next);
        next += w.len();
    }

    // What hangs snaps or falls, and then what that carried.
    let mut dropped: BTreeSet<Id> = BTreeSet::new();
    let (ids, sizes, up) = loop {
        let mut ids: Vec<Id> = Vec::with_capacity(next);
        let mut gone: Vec<bool> = Vec::with_capacity(next);
        // What each of the courses' stones touches from above, along the wall.
        let mut touching: Vec<Vec<(Option<usize>, [f64; 2])>> = Vec::with_capacity(cells.len());
        let mut stones: Vec<Stone> = Vec::with_capacity(next);
        let mut sizes: Vec<Lost> = Vec::with_capacity(next);
        for c in cells.iter() {
            let s = (c.lo[0] + c.lo[1] + c.hi[0] + c.hi[1]) / 4.0;
            let y = (c.y[0] + c.y[1]) / 2.0;
            let own = [c.lo[0], c.hi[0]];
            let wide = ((c.hi[0] + c.hi[1] - c.lo[0] - c.lo[1]) / 2.0).max(1e-6);
            let at = plain.at(s, (c.d[0] + c.d[1]) / 2.0);
            // A corner's stones go by the corner's height alone and bear on the
            // other wall's too, so both walls' stand or fall together.
            let mut beds = Vec::new();
            let mut on = Vec::new();
            if let Some(e) = cornered(c) {
                gone.push(profile(&f.broken, [0.0, length][e], round) < y);
                beds.push(bed(
                    None,
                    [c.lo[0].min(c.lo[1]), c.hi[0].max(c.hi[1])],
                    c.d,
                    0.0,
                ));
            } else {
                let holds = left(s, y, (c.d[0] + c.d[1]) / 2.0) >= y - jag(c);
                gone.push(dropped.contains(&c.id) || !(crossed.contains(&c.id) || holds));
                if c.id[0] == 0 {
                    beds.push(bed(None, own, c.d, 0.0));
                    on.push((None, own));
                }
            }
            for &k in c.id[0].checked_sub(1).map_or(&[][..], |r| &rows[r]) {
                let under = &cells[k];
                if let (Some(s), Some(d)) =
                    (meet(own, [under.lo[1], under.hi[1]]), across(c.d, under.d))
                {
                    beds.push(bed(Some(k), s, d, 0.0));
                    on.push((Some(k), s));
                }
            }
            let reach = [c.lo[0].min(c.lo[1]), c.hi[0].max(c.hi[1])];
            for ((_, h, wedges), first) in heads.iter().zip(&first) {
                for (i, w) in wedges.iter().enumerate() {
                    // Its back runs from its third corner to its fourth.
                    let (a, b) = (w[2], w[3]);
                    let (low, high) = (a.y.min(b.y), a.y.max(b.y));
                    let slope = ((b.y - a.y) / (b.x - a.x)).abs();
                    // The crown's wedge rises to the arc, over its back's chord.
                    let high =
                        if low <= h.crown() && a.x.min(b.x) < h.mid() && a.x.max(b.x) > h.mid() {
                            h.crown()
                        } else {
                            high
                        };
                    if high < c.y[0] - 1e-6 || low > c.y[1] {
                        continue;
                    }
                    if let Some(s) = meet(reach, [a.x.min(b.x), a.x.max(b.x)]) {
                        on.push((Some(first + i), s));
                        if slope <= 1.7 {
                            beds.push(bed(Some(first + i), s, c.d, slope));
                        }
                    }
                }
            }
            touching.push(on);
            ids.push(c.id);
            sizes.push(Lost {
                s,
                y: y - ground,
                size: [wide, c.y[1] - c.y[0], c.d[1] - c.d[0]],
            });
            stones.push(Stone {
                centre: DVec3::new(at.x, y, at.y),
                weight: wide * (c.y[1] - c.y[0]) * (c.d[1] - c.d[0]),
                beds,
            });
        }
        for ((k, h, wedges), first) in heads.iter().zip(&first) {
            let n = wedges.len();
            // A springer's seat on the courses, from `s`.
            let seat = |s: [f64; 2], slope: f64| -> Vec<Bed> {
                if h.spring <= ground + 1e-6 {
                    return vec![bed(None, s, through, slope)];
                }
                cells
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.y[0] < h.spring - 1e-6 && c.y[1] >= h.spring - 1e-6)
                    .filter_map(|(i, c)| {
                        Some(bed(Some(i), meet(s, [c.lo[1], c.hi[1]])?, c.d, slope))
                    })
                    .collect()
            };
            for (i, w) in wedges.iter().enumerate() {
                let c = w.iter().sum::<DVec2>() / w.len() as f64;
                let at = plain.at(c.x, -thickness / 2.0);
                // Its joints: from its second corner to its third, and from its
                // fourth to its first.
                let joint = |a: DVec2, b: DVec2| {
                    let v = b - a;
                    ([a.x.min(b.x), a.x.max(b.x)], (v.y / v.x).abs())
                };
                let mut beds = Vec::new();
                if h.arc.is_none() {
                    beds.extend(seat([w[0].x, h.cut.s[0]], 0.0));
                    beds.extend(seat([h.cut.s[1], w[1].x], 0.0));
                } else {
                    for (last, on, (s, slope)) in [
                        (i == 0, i.wrapping_sub(1), joint(w[1], w[2])),
                        (i + 1 == n, i + 1, joint(w[3], w[0])),
                    ] {
                        if last {
                            beds.extend(seat(s, slope));
                        } else {
                            beds.push(bed(Some(first + on), s, through, slope));
                        }
                    }
                }
                ids.push([HEAD, *k, 0, i]);
                sizes.push(Lost {
                    s: c.x,
                    y: c.y - ground,
                    size: [area(w).abs() / h.cut.ring, h.cut.ring, thickness],
                });
                gone.push(left(c.x, c.y, -thickness / 2.0) < c.y);
                stones.push(Stone {
                    centre: DVec3::new(at.x, c.y, at.y),
                    weight: area(w).abs() * thickness,
                    beds,
                });
            }
        }
        let up = support::standing(&stones, &gone, FRICTION);
        let mut still = true;
        for (i, c) in cells.iter_mut().enumerate() {
            if !up[i] || cornered(c).is_some() {
                continue;
            }
            let (a, b) = (touching[i].iter())
                .filter(|(on, _)| on.is_none_or(|k| up[k]))
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), (_, s)| {
                    (a.min(s[0]), b.max(s[1]))
                });
            let reach = [c.lo[0].min(c.lo[1]), c.hi[0].max(c.hi[1])];
            let most = HANG * (reach[1] - reach[0]);
            let hangs = [a - reach[0] > most, reach[1] - b > most];
            // Up from where it is last carried, back over what carries it.
            let back = 0.25 * (c.y[1] - c.y[0]);
            let holds = match hangs {
                [false, false] => continue,
                [true, true] => false,
                [true, false] => {
                    let p = a.max(c.lo[0]);
                    snap(c, 0, [p, (p + back).max(c.lo[1])])
                }
                [false, true] => {
                    let p = b.min(c.hi[0]);
                    snap(c, 1, [p, (p - back).min(c.hi[1])])
                }
            };
            if !holds {
                dropped.insert(c.id);
            }
            still = false;
        }
        if still {
            break (ids, sizes, up);
        }
    };
    let mut lost: Vec<Lost> = (sizes.iter().zip(&up))
        .filter_map(|(l, up)| (!up).then_some(*l))
        .collect();
    lost.extend(off);
    let down = (ids.into_iter().zip(up))
        .filter_map(|(id, up)| (!up).then_some(id))
        .collect();
    (Ruin { down, snapped }, lost)
}

/// The runs of a stretch's `n` stones that stand, parted where one snapped.
fn runs(ruin: &Ruin, [row, si, leaf]: [usize; 3], n: usize) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let id = |i: usize| [row, si, leaf, i];
    for i in (0..n).filter(|&i| !ruin.down.contains(&id(i))) {
        match out.last_mut() {
            Some(r) if r.1 == i && !ruin.snapped(id(i), 0) && !ruin.snapped(id(i - 1), 1) => {
                r.1 = i + 1;
            }
            _ => out.push((i, i + 1)),
        }
    }
    out
}

/// The inner leaf's stones `run` of a stretch.
#[allow(clippy::too_many_arguments)]
fn leaf(
    blocks: &mut Vec<Block>,
    m: &Masonry,
    y: [f64; 2],
    inside: &Span,
    shape: &dyn Fn(usize) -> Shape,
    n: usize,
    run: (usize, usize),
    thickness: f64,
    broken: bool,
    seed: u64,
) {
    let long = |i: usize| inside.hi[i] - inside.lo[i];
    if long(0) < 0.1 * m.length && long(1) < 0.1 * m.length {
        return;
    }
    for k in run.0..run.1 {
        let own = shape(k);
        let ends = [
            match k {
                _ if own.snapped[0] => End::Free,
                0 => inside.ends[0],
                k if k == run.0 => End::Free,
                _ => End::Joint,
            },
            match k + 1 {
                _ if own.snapped[1] => End::Free,
                k if k == n => inside.ends[1],
                k if k == run.1 => End::Free,
                _ => End::Joint,
            },
        ];
        let depth = if ends.contains(&End::Side) {
            thickness / 2.0 - m.joint / 2.0
        } else {
            (m.bed * (0.85 + 0.3 * unit(seed ^ (k as u64) << 8 ^ 5))).min(thickness / 2.0)
        };
        push(
            blocks,
            m,
            y,
            own,
            ends,
            [-thickness, depth - thickness],
            [true, false],
            broken && ends.contains(&End::Free),
            mix64(seed ^ (k as u64) << 8 ^ 11),
        );
    }
}

/// A course's stone between two edges, its joints taken off it.
#[allow(clippy::too_many_arguments)]
fn push(
    blocks: &mut Vec<Block>,
    m: &Masonry,
    y: [f64; 2],
    Shape { lo, hi, snapped }: Shape,
    ends: [End; 2],
    d: [f64; 2],
    shown: [bool; 2],
    torn: bool,
    seed: u64,
) {
    let gap = m.joint / 2.0;
    let off = [(ends[0], lo), (ends[1], hi)].map(|(e, at)| match e {
        End::Joint => gap,
        // An arc's back bulges past the line between its ends.
        End::Back => {
            let (dx, dy) = (at[1] - at[0], y[1] - y[0]);
            m.joint + 0.12 * (dx * dx + dy * dy).sqrt()
        }
        _ => 0.0,
    });
    let q = tidy(outline(y, lo, hi, [gap; 2], off, false), 3.0 * m.ease);
    if q.len() < 3 || area(&q) < 0.05 * m.course * m.course {
        return;
    }
    blocks.push(Block {
        outline: q,
        d,
        shown,
        ends,
        torn,
        snapped,
        seed,
    });
}

/// The stones over an opening, as outlines without their joints.
fn head(h: &Hole, m: &Masonry) -> Vec<Vec<DVec2>> {
    let c = &h.cut;
    let Some(a) = h.arc else {
        let (s0, s1) = (c.s[0] - c.ring, c.s[1] + c.ring);
        return vec![vec![
            DVec2::new(s0, c.y[1]),
            DVec2::new(s1, c.y[1]),
            DVec2::new(s1, c.y[1] + c.ring),
            DVec2::new(s0, c.y[1] + c.ring),
        ]];
    };
    let along = 2.0 * a.half * (a.radius + a.ring / 2.0);
    let n = ((along / m.course / 2.0).round().clamp(1.0, 256.0) as usize) * 2 + 1;
    let step = 2.0 * a.half / n as f64;
    // The flat underside of a wedge touches the arc: never inside it.
    let under = a.radius / double::cos(step / 2.0);
    let at = |r: f64, t: f64| {
        let (s, c) = double::sin_cos(t);
        DVec2::new(a.mid + r * s, a.centre + r * c)
    };
    (0..n)
        .map(|i| {
            let t0 = a.half - i as f64 * step;
            let t1 = t0 - step;
            let outer = a.radius + a.ring;
            vec![at(under, t1), at(under, t0), at(outer, t0), at(outer, t1)]
        })
        .collect()
}

/// A head's stone `q` with its two joints (`under` false) or its underside
/// (true) moved in by `by`.
fn inset(q: &[DVec2], by: f64, under: bool) -> Vec<DVec2> {
    let n = q.len();
    let mut out = q.to_vec();
    // Its outline runs along its underside first, then a joint, its back
    // and the other joint.
    for i in if under { vec![0] } else { vec![1, 3] } {
        let (a, b) = (q[i], q[(i + 1) % n]);
        let inward = (b - a).normalize().perp();
        out = clip(&out, a + inward * by, inward);
        if out.len() < 3 {
            return Vec::new();
        }
    }
    out
}

/// The rubble a break lays bare between the leaves, on every stretch with
/// nothing over it: loose stones no higher over it than [`RUBBLE`] of a
/// course, and for a body the slabs (outline and depths) of their mean
/// height.
#[allow(clippy::type_complexity)]
fn rubble(
    standing: &[Vec<Span>],
    levels: &[f64],
    m: &Masonry,
    round: Option<f64>,
    mitre: &dyn Fn(usize, f64) -> f64,
    seed: u64,
) -> (Vec<Block>, Vec<(Vec<DVec2>, [f64; 2])>) {
    let mut out = Vec::new();
    let mut pads = Vec::new();
    let shifts: &[f64] = if round.is_some() {
        &[-1.0, 0.0, 1.0]
    } else {
        &[0.0]
    };
    for (row, spans) in standing.iter().enumerate() {
        let top = levels[row + 1];
        for (si, s) in spans.iter().enumerate() {
            // Rows of them across the depth between the two leaves' stones.
            let whole = s.d[1] >= 0.0 && s.d[0] > -2.0 * m.bed;
            let (d0, d1) = (
                s.d[0] + if whole { 0.0 } else { 0.6 * m.bed },
                s.d[1] - if s.d[1] >= 0.0 { 0.8 * m.bed } else { 0.0 },
            );
            let size = 0.45 * m.course;
            let rows = ((d1 - d0) / (0.8 * size)).floor().max(0.0) as usize;
            if rows == 0 {
                continue;
            }
            // What lies open of its top, clear of the corners' mitres and of
            // a tip along an arc's back.
            let tip = |e: usize, at: [f64; 2]| {
                let out = if e == 0 { at[0] > at[1] } else { at[1] > at[0] };
                if s.ends[e] == End::Back && out {
                    at[0]
                } else {
                    at[1]
                }
            };
            let mut open = vec![[
                tip(0, s.lo).max(mitre(0, d0)).max(mitre(0, d1)),
                tip(1, s.hi).min(mitre(1, d0)).min(mitre(1, d1)),
            ]];
            for t in standing.get(row + 1).into_iter().flatten() {
                if t.d[0] >= s.d[1] || t.d[1] <= s.d[0] {
                    continue;
                }
                for k in shifts {
                    let by = k * round.unwrap_or(0.0);
                    let over = [t.lo[0].min(t.lo[1]) + by, t.hi[0].max(t.hi[1]) + by];
                    open = open
                        .into_iter()
                        .flat_map(|o| [[o[0], o[1].min(over[0])], [o[0].max(over[1]), o[1]]])
                        .filter(|o| o[1] - o[0] > 1e-6)
                        .collect();
                }
            }
            for (oi, [a, b]) in open.into_iter().enumerate() {
                let n = ((b - a) / (0.7 * size)).floor().max(0.0) as usize;
                let (mut heaped, mut covered) = (0.0, 0.0);
                for k in 0..n * rows {
                    let (i, j) = (k / rows, k % rows);
                    let h = mix64(
                        seed ^ (row as u64) << 40
                            ^ (si as u64) << 28
                            ^ (oi as u64) << 20
                            ^ k as u64,
                    );
                    let draw = |q: u64| unit(mix64(h ^ q));
                    let at = a + (i as f64 + 0.2 + 0.6 * draw(1)) * (b - a) / n as f64;
                    // Many small ones to a large one.
                    let r = size * (0.3 + 0.75 * draw(2) * draw(2));
                    let mid = d0 + (j as f64 + 0.3 + 0.4 * draw(5)) * (d1 - d0) / rows as f64;
                    let deep = r * (0.7 + 0.5 * draw(6));
                    let d = [(mid - deep).max(s.d[0]), (mid + deep).min(s.d[1])];
                    if draw(3) < 0.08 || at - r < a || at + r > b {
                        continue;
                    }
                    let high = (RUBBLE * m.course * (0.35 + 0.65 * draw(4))).min(1.3 * r);
                    let points: Vec<DVec2> = (0..7)
                        .map(|p| {
                            let t = (f64::from(p) + 0.7 * draw(10 + p as u64)) / 7.0;
                            let (sn, cs) = double::sin_cos(double::TAU * t);
                            DVec2::new(at + r * cs, top + high * sn)
                        })
                        .collect();
                    let over = area(&clip(&points, DVec2::new(0.0, top), DVec2::Y));
                    let q = clip(&points, DVec2::new(0.0, top - 0.3 * high), DVec2::Y);
                    let q = tidy(q, 3.0 * m.ease);
                    if q.len() < 4 || area(&q) <= 0.0 {
                        continue;
                    }
                    heaped += over * (d[1] - d[0]);
                    covered += 2.0 * r * (d[1] - d[0]);
                    out.push(Block {
                        outline: q,
                        d,
                        shown: [true; 2],
                        ends: [End::Joint; 2],
                        torn: true,
                        snapped: [false; 2],
                        seed: h,
                    });
                }
                // A foot stands on the stones, not in the gaps between.
                let mean = heaped / covered;
                if covered > 0.3 * (b - a) * (d1 - d0) {
                    let q = [[a, top], [b, top], [b, top + mean], [a, top + mean]];
                    pads.push((q.map(DVec2::from_array).to_vec(), [d0, d1]));
                }
            }
        }
    }
    (out, pads)
}

/// The most a loose stone on a break stands over it, of a course.
pub const RUBBLE: f64 = 0.3;

#[cfg(test)]
mod tests;
