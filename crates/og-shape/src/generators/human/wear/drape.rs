//! How cloth that hangs round the trunk falls over what a bend moves under
//! it. It is followed down from below the chest in upright strips: each goes
//! on as at rest, and where something is in the way it turns outward along it.
//! So a hem keeps its length and lies on a lifted thigh. A thigh folded
//! against the belly leaves no room for that: there it rides up to the crease.
use super::fit::{Body, smooth};
use super::layer::Volume;
use glam::{DQuat, DVec3};
use og_core::math::double::{atan2, cos, sin};
use std::f64::consts::TAU;

/// Strips round the trunk.
const STRIPS: usize = 96;
/// The length of a strip's pieces.
const STEP: f64 = 0.005;
/// What a strip turns by at a time to get past something, and at most.
const TURN: f64 = TAU / 36.0;
const TURNS: usize = 17;
/// How far the back bows as a thigh rises, in radians: a run's.
const BOW: f64 = 0.3;
/// How far past the body's middle a thigh can reach, in metres.
const ACROSS: f64 = 0.1;
/// The width in which two folded thighs share what hangs between them.
const HALF: f64 = 0.12;
/// Passes that even strips out with those beside them.
const EVEN: usize = 8;
/// A thigh lifted further than this, in radians, meets the belly.
pub(super) const FOLD: f64 = 1.9;
/// How many pieces more than the strip beside it one can keep as they ride up.
const STEEP: f64 = 1.0;

/// The bow of a back, about where it meets the hips.
pub(super) struct Bow {
    from: DVec3,
    turn: DQuat,
    /// The bones it moves.
    pub moves: Vec<bool>,
}

impl Bow {
    pub fn new(body: &Body<'_>) -> Self {
        let bones = &body.shaped.bones;
        let spine = usize::from(body.bone("spine"));
        let up = |i: usize| core::iter::successors(Some(i), |&i| bones[i].parent);
        Self {
            from: body.head("spine"),
            turn: DQuat::from_xyzw(sin(BOW / 2.0), 0.0, 0.0, cos(BOW / 2.0)),
            moves: (0..bones.len())
                .map(|i| up(i).any(|i| i == spine))
                .collect(),
        }
    }

    /// Where a bone of the back is when it is bowed.
    pub fn bone(&self, (turn, to): (DQuat, DVec3)) -> (DQuat, DVec3) {
        (self.turn * turn, self.at(to))
    }

    fn at(&self, p: DVec3) -> DVec3 {
        self.turn * (p - self.from) + self.from
    }
}

/// A garment's cloth round the trunk, at rest.
pub(super) struct Drape {
    /// The height it hangs from and the trunk's middle.
    from: DVec3,
    /// Each strip from there down, and how much of it the back carries.
    strips: Vec<Vec<(DVec3, f64)>>,
    pub bow: Bow,
    /// The height of the crease that a folded thigh makes.
    crease: f64,
    /// The vertices that hang, where each is among the strips and how much
    /// of it hangs.
    hung: Vec<(usize, [f64; 2], f64)>,
}

fn outward(strip: usize) -> DVec3 {
    let turn = TAU * strip as f64 / STRIPS as f64;
    DVec3::new(sin(turn), 0.0, cos(turn))
}

impl Drape {
    pub fn new(body: &Body<'_>, cloth: &[DVec3], has: impl Fn(usize) -> bool) -> Self {
        // A thigh folded up reaches the waist.
        let top = (body.waist + body.armpit) / 2.0;
        let from = DVec3::new(0.0, top, body.head("hips").z);
        let arm = |i: usize| body.arms[0][i] + body.arms[1][i];
        let hung: Vec<(usize, [f64; 2], f64)> = (0..cloth.len())
            .filter(|&i| has(i) && !body.near[i].is_empty() && cloth[i].y < from.y)
            .filter_map(|i| {
                let o = cloth[i] - from;
                let strip = (atan2(o.x, o.z) / TAU).rem_euclid(1.0) * STRIPS as f64;
                let share = 1.0 - smooth(arm(i) / 0.1);
                (share > 0.0).then_some((i, [strip, -o.y / STEP], share))
            })
            .collect();
        let rows = hung.iter().map(|h| h.1[1]).fold(0.0, f64::max) as usize + 2;
        let bow = Bow::new(body);
        let back = |i: usize| -> f64 {
            let own = body.suit.joints[i].iter().zip(body.suit.weights[i]);
            own.filter(|(j, _)| bow.moves[usize::from(**j)])
                .map(|(_, w)| f64::from(w))
                .sum()
        };
        // The outermost cloth in each direction at each height, and its back's
        // share.
        let mut reach = vec![vec![(0.0f64, 0.0f64); rows]; STRIPS];
        for t in body.faces.iter() {
            if t.iter().any(|&i| arm(i as usize) > 0.1) {
                continue;
            }
            let [a, b, c] = t.map(|i| cloth[i as usize] - from);
            let own = t.map(|i| back(i as usize));
            let own = (own[0] + own[1] + own[2]) / 3.0;
            let (low, high) = (a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y));
            let first = (-high / STEP).ceil().max(0.0) as usize;
            let end = ((-low / STEP).floor() + 1.0).max(0.0) as usize;
            for row in first..end.min(rows) {
                let y = -(row as f64) * STEP;
                // The face's chord at this height.
                let mut ends: Vec<DVec3> = Vec::with_capacity(3);
                for (a, b) in [(a, b), (b, c), (c, a)] {
                    if (a.y <= y) != (b.y <= y) {
                        ends.push(a.lerp(b, (y - a.y) / (b.y - a.y)));
                    }
                }
                let [p, q] = ends[..] else { continue };
                for (strip, reach) in reach.iter_mut().enumerate() {
                    let way = outward(strip);
                    let side = |p: DVec3| p.x * way.z - p.z * way.x;
                    let (sp, sq) = (side(p), side(q));
                    if (sp <= 0.0) != (sq <= 0.0) {
                        let r = p.lerp(q, sp / (sp - sq)).dot(way);
                        if r > reach[row].0 {
                            reach[row] = (r, own);
                        }
                    }
                }
            }
        }
        let strips = reach.iter().enumerate().map(|(strip, reach)| {
            let mut last = 0.0;
            let at = reach.iter().enumerate().map(|(row, &(r, own))| {
                // Below the crotch nothing is ahead or behind: straight down.
                if r > last * 0.8 {
                    last = r;
                }
                let at = from + outward(strip) * last - DVec3::Y * (row as f64 * STEP);
                (at, own)
            });
            at.collect()
        });
        Self {
            from,
            strips: strips.collect(),
            bow,
            crease: body.head("leftUpperLeg").y,
            hung,
        }
    }

    /// How far each strip moves as it is followed down past what `holds` a
    /// point, by how much of it the back carries.
    fn over(&self, holds: &dyn Fn(DVec3, f64) -> bool) -> Vec<Vec<DVec3>> {
        let mut moved: Vec<Vec<DVec3>> = Vec::with_capacity(STRIPS);
        for (strip, own) in self.strips.iter().enumerate() {
            let out = outward(strip);
            let mut p = own[0].0;
            let mut to = vec![DVec3::ZERO];
            for ((a, _), (b, back)) in own.iter().zip(&own[1..]) {
                let v = *b - *a;
                let (ahead, down) = (v.dot(out), -v.y);
                let way = |k: usize| {
                    let (s, c) = (sin(TURN * k as f64), cos(TURN * k as f64));
                    out * (ahead * c + down * s) - DVec3::Y * (down * c - ahead * s)
                };
                let free = (0..TURNS).map(way).find(|v| !holds(p + *v, *back));
                p += free.unwrap_or(out * v.length());
                to.push(p - *b);
            }
            moved.push(to);
        }
        // Strips hold on to each other and bend no sharper than cloth, but
        // are drawn into nothing.
        for _ in 0..EVEN {
            let next = |s: usize, k: usize| {
                let (l, r) = (&moved[(s + STRIPS - 1) % STRIPS], &moved[(s + 1) % STRIPS]);
                let own = &moved[s];
                let along = own[k.saturating_sub(1)] + own[(k + 1).min(own.len() - 1)];
                let to = own[k] * 0.4 + (l[k] + r[k]) * 0.2 + along * 0.1;
                let into = to != own[k] && {
                    let (at, back) = self.strips[s][k];
                    holds(at + to, back)
                };
                if into { own[k] } else { to }
            };
            let strip = |s: usize| (0..moved[s].len()).map(|k| next(s, k)).collect();
            moved = (0..STRIPS).map(strip).collect();
        }
        moved
    }

    /// How far each strip moves as it rides up to where `holds` stops it, but
    /// no higher than the crease.
    fn up(&self, holds: &dyn Fn(DVec3, f64) -> bool) -> Vec<Vec<DVec3>> {
        let least = (self.from.y - self.crease) / STEP;
        let free = self.strips.iter().map(|own| {
            let hit = own.iter().position(|(p, back)| holds(*p, *back));
            (hit.unwrap_or(own.len()) as f64).max(least)
        });
        let free: Vec<f64> = free.collect();
        let kept = (0..STRIPS).map(|s| {
            let past = |o: usize| s.abs_diff(o).min(STRIPS - s.abs_diff(o)) as f64;
            let by = free.iter().enumerate().map(|(o, f)| f + past(o) * STEEP);
            by.fold(f64::INFINITY, f64::min)
        });
        let mut kept: Vec<f64> = kept.collect();
        for _ in 0..EVEN / 2 {
            let beside = |s: usize| kept[(s + STRIPS - 1) % STRIPS] + kept[(s + 1) % STRIPS];
            kept = (0..STRIPS)
                .map(|s| (beside(s) + kept[s] * 2.0) / 4.0)
                .collect();
        }
        let strips = self.strips.iter().zip(kept).map(|(own, kept)| {
            let share = (kept / own.len() as f64).min(1.0);
            let to = |k: usize| {
                let at = k as f64 * share;
                let i = at as usize;
                own[i].0.lerp(own[(i + 1).min(own.len() - 1)].0, at.fract()) - own[k].0
            };
            (0..own.len()).map(to).collect()
        });
        strips.collect()
    }

    /// Lets `cloth` fall over what `volume` encloses, and `bowed` with the back
    /// bowed, or ride up where a thigh is `folded`, moved on the `side` that
    /// is positive to the left. The other side is its own leg's, so that two
    /// lifted at once move what hangs between them no further than one.
    pub fn fall(
        &self,
        [volume, bowed]: &[Volume; 2],
        folded: bool,
        side: f64,
        cloth: &mut [DVec3],
        rest: &[DVec3],
    ) {
        let holds =
            |p: DVec3, back: f64| volume.holds(p) || bowed.holds(p.lerp(self.bow.at(p), back));
        let moved = if folded {
            self.up(&holds)
        } else {
            self.over(&holds)
        };
        for &(i, [strip, row], share) in &self.hung {
            let (s, k) = (strip as usize % STRIPS, row as usize);
            let (fs, fk) = (strip.fract(), row.fract());
            let at = |s: usize| moved[s % STRIPS][k].lerp(moved[s % STRIPS][k + 1], fk);
            let near = if folded {
                smooth(rest[i].x * side / HALF + 0.5)
            } else {
                smooth((rest[i].x * side + ACROSS) / 0.08)
            };
            let to = rest[i] + at(s).lerp(at(s + 1), fs) * near;
            // Above, the cloth is the body's.
            let share = share * smooth((self.from.y - rest[i].y) / 0.05);
            cloth[i] = cloth[i].lerp(to, share);
        }
    }
}
