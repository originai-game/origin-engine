//! `og.Gait`: a legged skeleton walks, trots and gallops by where its feet
//! fall. The game moves the entity; this reads how fast it goes and turns,
//! keeps each leg's phase, plants its foot on the ground ahead and holds it
//! there until its turn to step, then bends the legs (within their
//! og.JointLimit) from the body to the feet. No clip is played, so legs of
//! any length and number step as their own size asks.

use super::constraints::{Limits, resolve_bone};
use super::*;
use og_core::math::{atan2, cos, exp, pow, quat_from_axis_angle, sin, smoothstep01, wrap_angle};
use std::f32::consts::{PI, TAU};

const GRAVITY: f32 = 9.81;
/// Seconds the measured speed, turn and ground settle over.
const SETTLE: f32 = 0.12;
/// How far off its place a standing foot is left, in leg lengths.
const LOOSE: f32 = 0.08;
/// The most a foot lands ahead of its place, or leaves behind it, in leg
/// lengths.
const HALF_STEP: f32 = 0.45;
/// How much of its legs' length a body sinks by, for the square of how far
/// its feet stand ahead of their place.
const SINK: f32 = 0.27;
/// A joint without an og.JointLimit bends this far either way (radians): a
/// leg of two bones folds its knee past a right angle to step.
const FREE: f32 = 2.0;

/// A leg as this tick finds it.
pub(super) struct Leg {
    pub entity: Entity,
    pub state: GaitLeg,
    /// The turning bones, from the body down, then the one that stands.
    chain: Vec<u32>,
    /// At rest in model space: its first joint, the last bone's joint and
    /// the lowest point under that bone.
    hip: Vec3,
    ankle: Vec3,
    sole: Vec3,
    /// Its share of the cycle, 0..1.
    offset: f32,
}

/// What the legs do together at a speed: the shares of a cycle a foot
/// stands, the left and right of a pair are apart, and each pair follows
/// the one behind it; and cycles per second.
struct Pace {
    stand: f32,
    apart: f32,
    lag: f32,
    rate: f32,
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// A leg's stride and stance by its dynamic similarity to other animals
/// (Alexander and Jayes 1983): Froude number `fr`, leg length `l` (m),
/// `speed` (m/s), blended between the patterns of walk, trot and gallop by
/// `gait` 0..2 for `pairs` pairs of legs.
fn pace(fr: f32, l: f32, speed: f32, gait: f32, pairs: usize) -> Pace {
    let stride = (2.3 * pow(fr.max(1e-4), 0.3) * l).max(1e-4);
    let run = (gait - 1.0).clamp(0.0, 1.0);
    // A foot cannot stand for longer than the leg reaches over it.
    let stand = (0.52 * pow(fr.max(1e-4), -0.14))
        .min(2.0 * HALF_STEP * l / stride)
        .clamp(0.2, 0.8);
    Pace {
        stand,
        apart: mix(0.5, 0.12, run),
        lag: mix(0.5 / pairs as f32, 0.5, gait.min(1.0)),
        rate: speed / stride,
    }
}

/// The model-space transforms of `w`'s nodes.
fn model(w: &Work) -> Vec<Trs> {
    let mut out: Vec<Trs> = Vec::with_capacity(w.asset.nodes.len());
    for (n, local) in w.asset.nodes.iter().zip(&w.pose.nodes) {
        out.push(match n.parent {
            NONE => *local,
            p => out[p as usize].mul(local),
        });
    }
    out
}

/// Reads the legs of `w`'s gait and where they stand at rest.
pub(super) fn legs(w: &Work, found: &[(Entity, GaitLeg)]) -> Result<Vec<Leg>> {
    let mut rest: Vec<Trs> = Vec::with_capacity(w.asset.nodes.len());
    for (n, local) in w.asset.nodes.iter().zip(w.asset.rest_pose()) {
        rest.push(match n.parent {
            NONE => local,
            p => rest[p as usize].mul(&local),
        });
    }
    let mut legs = Vec::with_capacity(found.len());
    for &(entity, state) in found {
        let foot = resolve_bone(w, &state.bone, state.foot, "og.GaitLeg.foot")?;
        let chain = ik::chain(&w.asset, foot, state.bones).ok_or_else(|| {
            invalid(format!(
                "og.GaitLeg: fewer than {} bones above '{}'",
                state.bones, w.asset.nodes[foot as usize].name
            ))
        })?;
        let ankle = rest[foot as usize].translation;
        legs.push(Leg {
            entity,
            state,
            hip: rest[chain[0] as usize].translation,
            ankle,
            sole: if state.sole == Vec3::ZERO {
                ankle.with_y(0.0)
            } else {
                state.sole
            },
            chain,
            offset: 0.0,
        });
    }
    Ok(legs)
}

/// Ranks the legs into pairs from the hindmost forwards (feet within a
/// quarter leg of each other are a pair) and answers each one's pair and how
/// many there are.
fn pairs(legs: &[Leg], length: f32) -> (Vec<usize>, usize) {
    let mut order: Vec<usize> = (0..legs.len()).collect();
    order.sort_by(|&a, &b| {
        let z = |i: usize| legs[i].sole.z;
        z(a).total_cmp(&z(b)).then(a.cmp(&b))
    });
    let (mut rank, mut pair, mut last) = (vec![0; legs.len()], 0, f32::NEG_INFINITY);
    for (k, &i) in order.iter().enumerate() {
        let z = legs[i].sole.z;
        if k == 0 {
            last = z;
        } else if z - last > 0.25 * length {
            pair += 1;
            last = z;
        }
        rank[i] = pair;
    }
    (rank, pair + 1)
}

/// One joint of a leg while it is solved.
struct Bend {
    /// Its rest rotation and offset in its parent.
    rest: Quat,
    at: Vec3,
    /// The axis it bends about and the one it swings about, at rest.
    hinge: Vec3,
    side: Vec3,
    low: f32,
    high: f32,
    swing: f32,
    /// How far it bends and swings now, and the bend it rests at when the
    /// foot leaves it free.
    bend: f32,
    sway: f32,
    ease: f32,
}

impl Bend {
    /// Takes up a local rotation: its turn about the hinge and what is left
    /// about the side.
    fn take(&mut self, local: Quat) {
        let q = unit(self.rest.conjugate() * local);
        let v = Vec3::new(q.x, q.y, q.z);
        let half = |axis: Vec3| wrap_angle(2.0 * atan2(v.dot(axis), q.w));
        self.bend = half(self.hinge).clamp(self.low, self.high);
        self.sway = half(self.side).clamp(-self.swing, self.swing);
    }

    fn local(&self) -> Quat {
        self.rest
            * quat_from_axis_angle(self.side, self.sway)
            * quat_from_axis_angle(self.hinge, self.bend)
    }
}

/// Where a leg's joints and its ankle are and how its lowest bone is turned,
/// from the frame its first joint hangs in.
fn reach(bends: &[Bend], base: Trs, foot: Vec3) -> (Vec<Vec3>, Vec<Quat>, Vec3, Quat) {
    let (mut at, mut turn) = (Vec::new(), Vec::new());
    let mut frame = base;
    for b in bends {
        let joint = frame.translation + frame.rotation * (b.at * frame.scale);
        at.push(joint);
        turn.push(frame.rotation);
        frame = Trs::new(joint, unit(frame.rotation * b.local()), frame.scale);
    }
    let end = frame.translation + frame.rotation * (foot * frame.scale);
    (at, turn, end, frame.rotation)
}

/// The foot at a leg's end.
struct Paw {
    /// Its joint in the lowest turning bone, its rest rotation there and its
    /// range.
    at: Vec3,
    rest: Quat,
    limit: Option<JointLimit>,
    /// From its joint to its sole, in its own frame.
    sole: Vec3,
    /// How it is turned in model space when it lies on the ground, in the
    /// lowest bone when it hangs, and how far it hangs, 0..1.
    lies: Quat,
    hangs: Quat,
    lifted: f32,
}

impl Paw {
    /// Its local rotation under a bone turned `above`, and how freely it
    /// keeps its own way as that bone turns: not at all once at its limit.
    fn turn(&self, above: Quat) -> (Quat, f32) {
        let want = nlerp(self.lies, unit(above * self.hangs), self.lifted);
        let local = unit(above.conjugate() * want);
        let held = self.limit.map_or(local, |j| j.clamp(self.rest, local));
        let free = held.dot(local).abs() > 0.99999;
        (held, if free { 1.0 - self.lifted } else { 0.0 })
    }
}

/// How much a joint's ease is worth against the foot's place, both as shares
/// of their whole: a leg gives up under a thousandth of its length to it.
const EASE: f32 = 3e-4;
/// How many times more it is worth in the air, where a leg folds its own way
/// and only passes near its foot's path.
const FOLD: f32 = 8.0;

/// Bends a leg so its paw's sole comes to `target` within its joints'
/// ranges, each as near its `ease` as that leaves it (damped least squares
/// that never takes a step for the worse, so it goes on smoothly from where
/// the leg was). Answers what is left between the sole and `target`.
fn bend(bends: &mut [Bend], base: Trs, paw: &Paw, target: Vec3, size: f32) -> Vec3 {
    let look = |bends: &[Bend]| {
        let (at, turn, ankle, above) = reach(bends, base, paw.at);
        let (local, free) = paw.turn(above);
        let sole = ankle + unit(above * local) * (paw.sole * base.scale);
        // A paw that keeps its own way is carried by its joint, one that
        // turns with the leg is swung whole.
        (at, turn, sole.lerp(ankle, free), (target - sole) / size)
    };
    let stiff = |low: f32, high: f32| {
        EASE * (1.0 + FOLD * paw.lifted) / ((high - low) * (high - low)).max(1e-4)
    };
    let cost = |bends: &[Bend], miss: Vec3| {
        let strain = |b: &Bend| {
            let bent = b.bend - b.ease;
            stiff(b.low, b.high) * bent * bent + stiff(-b.swing, b.swing) * b.sway * b.sway
        };
        miss.length_squared() + bends.iter().map(strain).sum::<f32>()
    };
    let (mut at, mut turn, mut end, mut miss) = look(bends);
    let mut now = cost(bends, miss);
    let mut damp = 1e-3;
    for _ in 0..48 {
        // Each turn a joint can make: how it pulls the foot, how stiffly it
        // keeps to its ease and how far that is, and the room it has.
        struct Turn {
            pull: Vec3,
            stiff: f32,
            back: f32,
            low: f32,
            high: f32,
            by: f32,
            open: bool,
        }
        let mut turns: Vec<Turn> = Vec::with_capacity(2 * bends.len());
        for (i, b) in bends.iter().enumerate() {
            let arm = (end - at[i]) / size;
            let swayed = turn[i] * b.rest;
            let hinge = swayed * quat_from_axis_angle(b.side, b.sway) * b.hinge;
            for (axis, x, ease, low, high) in [
                (hinge, b.bend, b.ease, b.low, b.high),
                (swayed * b.side, b.sway, 0.0, -b.swing, b.swing),
            ] {
                turns.push(Turn {
                    pull: axis.cross(arm),
                    stiff: stiff(low, high),
                    back: ease - x,
                    low: low - x,
                    high: high - x,
                    by: 0.0,
                    open: high > low,
                });
            }
        }
        // A turn that would leave its range stops at its end, and the rest
        // make up for it.
        let mut left = miss;
        loop {
            let mut m = og_core::glam::Mat3::IDENTITY;
            let mut need = left;
            for t in turns.iter().filter(|t| t.open) {
                let give = 1.0 / (t.stiff + damp);
                let p = t.pull;
                m += og_core::glam::Mat3::from_cols(p * p.x, p * p.y, p * p.z) * give;
                need -= p * (give * t.stiff * t.back);
            }
            let y = m.inverse() * need;
            let mut stopped = false;
            for t in turns.iter_mut().filter(|t| t.open) {
                let by = (t.pull.dot(y) + t.stiff * t.back) / (t.stiff + damp);
                t.by = by.clamp(t.low, t.high);
                if t.by != by {
                    t.open = false;
                    left -= t.pull * t.by;
                    stopped = true;
                }
            }
            if !stopped {
                break;
            }
        }
        let was: Vec<(f32, f32)> = bends.iter().map(|b| (b.bend, b.sway)).collect();
        let mut most = 0.0f32;
        for (b, t) in bends.iter_mut().zip(turns.chunks(2)) {
            b.bend = (b.bend + t[0].by).clamp(b.low, b.high);
            b.sway = (b.sway + t[1].by).clamp(-b.swing, b.swing);
            most = most.max(t[0].by.abs()).max(t[1].by.abs());
        }
        let next = look(bends);
        let then = cost(bends, next.3);
        if then <= now {
            (at, turn, end, miss) = next;
            now = then;
            damp = (damp * 0.2).max(1e-6);
            if most < 1e-4 {
                break;
            }
        } else {
            for (b, (x, y)) in bends.iter_mut().zip(was) {
                (b.bend, b.sway) = (x, y);
            }
            damp *= 6.0;
            if damp > 1e4 {
                break;
            }
        }
    }
    miss * size
}

/// Advances `gait` a tick and poses `w` by it.
pub(super) fn walk(
    ctx: &SystemContext<'_>,
    sh: &Shared,
    w: &mut Work,
    gait: &mut Gait,
    legs: &mut [Leg],
    limits: &Limits,
) -> Result<()> {
    if legs.is_empty() {
        return Ok(());
    }
    let dt = w.step;
    let frame = w.world_matrix();
    let (scale, turn, origin) = frame.to_scale_rotation_translation();
    let size = scale.y.abs().max(1e-6);
    let forward = turn * Vec3::Z;
    let heading = atan2(forward.x, forward.z);
    let model_length = legs
        .iter()
        .map(|l| l.hip.y - l.sole.y)
        .sum::<f32>()
        .max(1e-4)
        / legs.len() as f32;
    let length = model_length * size;

    // How the entity moved. A jump farther than its legs could take it is a
    // placement, not a step.
    let moved = origin - gait.place;
    let start = !gait.started || moved.length() > (60.0 * length * dt).max(length);
    if start {
        *gait = Gait {
            started: true,
            velocity: Vec3::ZERO,
            turn: 0.0,
            phase: 0.0,
            pattern: 0.0,
            lean: Vec3::ZERO,
            sink: 0.0,
            ..*gait
        };
    } else if dt > 0.0 {
        let k = 1.0 - exp(-dt / SETTLE);
        gait.velocity += (moved / dt - gait.velocity) * k;
        gait.turn += (wrap_angle(heading - gait.heading) / dt - gait.turn) * k;
    }
    gait.place = origin;
    gait.heading = heading;
    let velocity = gait.velocity.with_y(0.0);

    let (rank, rows) = pairs(legs, model_length);
    let half_body = legs
        .iter()
        .map(|l| l.sole.with_y(0.0).length() * size)
        .fold(0.0, f32::max);
    let speed = velocity.length() + gait.turn.abs() * half_body * 0.7;
    let froude = speed * speed / (GRAVITY * length);
    // Changes up a little later than down, so a speed between two gaits
    // stays in one.
    let above = |edge: f32, held: bool| froude > if held { edge * 0.8 } else { edge * 1.2 };
    let trots = above(0.5, gait.pattern > 0.5);
    let gallops = rows == 2 && above(3.0, gait.pattern > 1.5);
    let wanted = if gallops {
        2.0
    } else if trots {
        1.0
    } else {
        0.0
    };
    let p = pace(froude, length, speed, gait.pattern, rows);
    let change = dt * p.rate.max(1.0) * 0.8;
    gait.pattern += (wanted - gait.pattern).clamp(-change, change);
    for (l, &r) in legs.iter_mut().zip(&rank) {
        let right = if l.sole.x < 0.0 { 1.0 } else { 0.0 };
        l.offset = right * p.apart + r as f32 * p.lag;
    }

    let ground = |at: Vec3| -> Result<(Vec3, Vec3)> {
        let hit = match &sh.environment {
            Some(q) => q.raycast(
                ctx,
                at.with_y(origin.y + length),
                -Vec3::Y,
                2.5 * length,
                w.entity,
            )?,
            None => None,
        };
        Ok(hit.map_or((at.with_y(origin.y), Vec3::Y), |h| (h.point, h.normal)))
    };
    // Where a leg's foot would stand `ahead` seconds on.
    let place = |l: &Leg, ahead: f32| {
        let turned = quat_from_axis_angle(Vec3::Y, gait.turn * ahead);
        origin + velocity * ahead + turned * frame.transform_vector3(l.sole)
    };

    // The ground the body stands over: its height and slopes.
    let mut under = Vec::with_capacity(legs.len());
    for l in legs.iter() {
        under.push(ground(place(l, 0.0))?.0);
    }
    let n = legs.len() as f32;
    let middle = under.iter().sum::<Vec3>() / n;
    let slope = |axis: Vec3| {
        let (mut rise, mut run) = (0.0, 0.0);
        for u in &under {
            let along = (*u - middle).dot(axis);
            rise += along * (u.y - middle.y);
            run += along * along;
        }
        if run > 1e-8 { rise / run } else { 0.0 }
    };
    let flat = forward.with_y(0.0).normalize_or(Vec3::Z);
    let left = Vec3::Y.cross(flat);
    // It hangs lower the farther its feet stand from under it.
    let spread = if p.rate > 0.0 {
        0.5 * p.stand * speed / p.rate / length
    } else {
        0.0
    };
    let lean = Vec3::new(
        atan2(slope(flat), 1.0),
        (middle.y - origin.y) / size,
        atan2(slope(left), 1.0),
    );
    if start {
        gait.lean = lean;
    } else {
        gait.lean += (lean - gait.lean) * (1.0 - exp(-dt / SETTLE));
    }

    // Steps: cycles go on while the entity moves or a foot stands off its
    // place, and never slower than a leg of its length swings.
    let slowest = 0.5 * (GRAVITY / length).sqrt() / TAU;
    let going = froude > 6e-4;
    // The body sinks as its steps lengthen, and what its legs pulled it down
    // by it gives back over several cycles, so it does not pump at each step.
    let sink = SINK * spread * spread * model_length;
    let over = if sink > gait.sink {
        SETTLE
    } else {
        4.0 / p.rate.max(4.0 * slowest)
    };
    gait.sink += (sink - gait.sink) * (1.0 - exp(-dt / over));
    let loose = |l: &Leg| (l.state.at - place(l, 0.0)).with_y(0.0).length() > LOOSE * length;
    let busy = going || legs.iter().any(|l| !l.state.planted || loose(l));
    let rate = if busy { p.rate.max(slowest) } else { 0.0 };
    gait.phase += rate * dt;
    gait.phase -= gait.phase.floor();
    gait.stand = p.stand;

    let half_stance = if rate > 0.0 {
        0.5 * p.stand * velocity.length() / rate
    } else {
        0.0
    };
    let mut feet = Vec::with_capacity(legs.len());
    for i in 0..legs.len() {
        let phase = (gait.phase - legs[i].offset).rem_euclid(1.0);
        if start {
            let (at, _) = ground(place(&legs[i], 0.0))?;
            let s = &mut legs[i].state;
            (s.at, s.planted, s.swing, s.heading) = (at, true, 0.0, heading);
        }
        let airborne = (phase - p.stand) / (1.0 - p.stand);
        let l = &legs[i];
        if l.state.planted {
            // One that would trail too far by its turn (setting off, or as the
            // speed changes) steps early, while its pair and half the feet
            // stand.
            let behind = (place(l, 0.0) - l.state.at).dot(velocity.normalize_or_zero());
            let wait = if going {
                (p.stand - phase).max(0.0) / rate
            } else {
                0.0
            };
            let overrun = behind + velocity.length() * wait > 1.25 * half_stance.max(0.2 * length)
                || behind > 0.0 && l.state.error > 0.01 * length;
            let up = |j: &usize| !legs[*j].state.planted;
            let trails = overrun
                && 2 * (0..legs.len()).filter(up).count() < legs.len()
                && !(0..legs.len())
                    .filter(|&j| rank[j] == rank[i])
                    .any(|j| up(&j));
            let taut = l.state.at.distance(place(l, 0.0)) > 0.8 * length;
            if (0.0..0.6).contains(&airborne) && (going || loose(l)) || trails || taut {
                let s = &mut legs[i].state;
                (s.planted, s.swing) = (false, 0.0);
            }
        }
        let l = &legs[i];
        let (mut at, normal);
        if l.state.planted {
            at = l.state.at;
            normal = ground(at)?.1;
        } else {
            // Down again as its part of the cycle ends.
            let left = (1.0 - p.stand) / rate
                * if airborne >= 0.0 {
                    1.0 - airborne
                } else {
                    // Late, as the pattern changed under it.
                    0.4 * (1.0 - l.state.swing)
                };
            let t = if left <= dt {
                1.0
            } else {
                l.state.swing + (1.0 - l.state.swing) * dt / left
            };
            // It comes down as far ahead as it is left behind when it lifts.
            let lifts = if airborne >= 0.0 {
                left + p.stand / rate
            } else {
                left.max((p.stand - phase) / rate)
            };
            let ahead = if going { 0.5 * (left + lifts) } else { left };
            let mut to = place(l, ahead);
            let here = place(l, left);
            to = here + (to - here).clamp_length_max(HALF_STEP * length);
            let (land, slant) = ground(to)?;
            normal = slant;
            if t >= 1.0 {
                at = land;
                let s = &mut legs[i].state;
                (s.at, s.planted, s.swing, s.heading) = (land, true, 0.0, heading);
            } else {
                let from = l.state.at;
                at = from.lerp(land, smoothstep01(t));
                let lift = length * (0.07 + 0.09 * (froude * 0.4).min(1.0));
                at.y += lift * sin(PI * t);
                let over = ground(at)?.0.y;
                at.y = at.y.max(over + 0.25 * lift * sin(PI * t));
                legs[i].state.swing = t;
            }
        }
        feet.push((at, normal));
    }
    // The last pose is where the legs bend on from.
    let last = sh
        .states
        .get(&w.entity.to_bits())
        .map(|s| s.pose.as_slice())
        .filter(|p| !start && p.len() == w.pose.nodes.len());
    pose(w, gait, legs, limits, &feet, last)
}

/// Poses the body over the feet and the legs down to them.
fn pose(
    w: &mut Work,
    gait: &mut Gait,
    legs: &mut [Leg],
    limits: &Limits,
    feet: &[(Vec3, Vec3)],
    last_pose: Option<&[Trs]>,
) -> Result<()> {
    let frame = w.world_matrix();
    let inverse = frame.inverse();
    let (scale, turned, _) = frame.to_scale_rotation_translation();
    let size = scale.y.abs().max(1e-6);
    let n = legs.len() as f32;
    let length = legs.iter().map(|l| l.hip.y - l.sole.y).sum::<f32>() / n;
    let pivot = legs.iter().map(|l| l.hip).sum::<Vec3>() / n;
    let speed = gait.velocity.with_y(0.0).length();
    let froude = speed * speed / (GRAVITY * length * size);
    let moving = (froude * 8.0).min(1.0);

    // The body: along the ground's slope, and lowest as its legs carry it (twice a cycle; once in a gallop, which
    // rocks and bends the back instead).
    let run = (gait.pattern - 1.0).clamp(0.0, 1.0);
    let carried = TAU * (gait.phase - 0.5 * gait.stand);
    let bob = -(1.0 - run) * cos(2.0 * carried) * mix(0.008, 0.022, gait.pattern.min(1.0))
        - run * cos(carried) * 0.05;
    let rock = run * sin(carried) * 0.07;
    let rise = Vec3::Y * (gait.lean.y - gait.sink + length * bob * moving);
    let tilt = quat_from_axis_angle(Vec3::X, -0.85 * gait.lean.x + rock)
        * quat_from_axis_angle(Vec3::Z, 0.6 * gait.lean.z);
    let root = {
        let mut top = legs[0].chain[0];
        while w.asset.nodes[top as usize].parent != NONE {
            top = w.asset.nodes[top as usize].parent;
        }
        top
    };
    let body = &mut w.pose.nodes[root as usize];
    body.translation = pivot + rise + tilt * (body.translation - pivot);
    body.rotation = unit(tilt * body.rotation);

    // The back, from the hindmost legs' bone to the foremost's: into the
    // turn, and gathered and stretched in a gallop.
    let parent = |l: &Leg| w.asset.nodes[l.chain[0] as usize].parent;
    let by = |a: &&Leg, b: &&Leg| a.sole.z.total_cmp(&b.sole.z);
    let ends = (legs.iter().min_by(by), legs.iter().max_by(by));
    if let (Some(hind), Some(fore)) = ends {
        let (last, mut at) = (parent(hind), parent(fore));
        let mut back = Vec::new();
        while at != NONE && at != last {
            back.push(at);
            at = w.asset.nodes[at as usize].parent;
        }
        if at == last && !back.is_empty() {
            let share = 1.0 / back.len() as f32;
            let into = (gait.turn * 0.12).clamp(-0.3, 0.3) * share;
            let gather = run * cos(TAU * gait.phase) * 0.3 * share;
            for &b in &back {
                let node = &mut w.pose.nodes[b as usize];
                node.rotation = unit(
                    quat_from_axis_angle(Vec3::Y, into)
                        * quat_from_axis_angle(Vec3::X, gather)
                        * node.rotation,
                );
            }
        }
    }

    // Lower still while a standing leg falls short of its foot.
    for round in 0..3 {
        let at = model(w);
        let mut short = 0.0f32;
        let mut offs = Vec::with_capacity(legs.len());
        for (l, &(foot, normal)) in legs.iter_mut().zip(feet) {
            let off = plant(
                w, gait, l, limits, &at, foot, normal, &inverse, turned, length, last_pose,
            );
            l.state.error = off.length() * size;
            offs.push(off);
            // Only a foot left hanging over its place is nearer it lower.
            if l.state.planted {
                short = short.max(-off.y);
            }
        }
        if short < 1e-3 * length || round == 2 || gait.sink >= 0.3 * length {
            // A foot left behind out of its leg's reach is let go where it
            // is rather than dragged.
            for (l, off) in legs.iter_mut().zip(&offs) {
                let off = frame.transform_vector3(*off);
                let arm = frame.transform_vector3(l.sole);
                let goes = gait.velocity + (Vec3::Y * gait.turn).cross(arm);
                if l.state.planted && off.dot(goes) < 0.0 && off.length() > 0.02 * length * size {
                    let s = &mut l.state;
                    (s.at, s.planted, s.swing) = (s.at - off, false, 0.0);
                }
            }
            break;
        }
        let drop = (short * 1.5).min((0.3 * length - gait.sink).max(0.0));
        gait.sink += drop;
        w.pose.nodes[root as usize].translation.y -= drop;
    }
    Ok(())
}

/// Bends one leg from its rest to stand its sole on `foot`.
#[allow(clippy::too_many_arguments)]
fn plant(
    w: &mut Work,
    gait: &Gait,
    l: &Leg,
    limits: &Limits,
    at: &[Trs],
    foot: Vec3,
    normal: Vec3,
    inverse: &Mat4,
    turned: Quat,
    length: f32,
    last_pose: Option<&[Trs]>,
) -> Vec3 {
    let key = w.entity.to_bits();
    let top = w.asset.nodes[l.chain[0] as usize].parent;
    let base = if top == NONE {
        Trs::IDENTITY
    } else {
        at[top as usize]
    };
    let goal = inverse.transform_point3(foot);
    let folded = if l.state.planted {
        0.0
    } else {
        let up = sin(PI * l.state.swing);
        up * up
    };
    let rest = |node: u32| w.asset.nodes[node as usize].rest;
    let down = (l.sole - l.hip).normalize_or(-Vec3::Y);
    let joint = |node: u32| {
        // A hinge without a limit bends across the way the creature faces.
        let r = rest(node);
        let mut to_model = r.rotation;
        let mut up = w.asset.nodes[node as usize].parent;
        while up != NONE {
            to_model = rest(up).rotation * to_model;
            up = w.asset.nodes[up as usize].parent;
        }
        let limit = limits.get(&(key, node));
        let hinge = limit
            .map(|j| j.axis)
            .and_then(Vec3::try_normalize)
            .unwrap_or(to_model.conjugate() * Vec3::X);
        let side = hinge
            .cross(to_model.conjugate() * down)
            .normalize_or(hinge.any_orthonormal_vector());
        let (low, high, swing) = limit.map_or((-FREE, FREE, 0.15 * FREE), |j| {
            (j.twist_min.max(-PI), j.twist_max.min(PI), j.swing.min(1.2))
        });
        Bend {
            rest: r.rotation,
            at: r.translation,
            hinge,
            side,
            low,
            high,
            swing,
            bend: 0.0,
            sway: 0.0,
            ease: 0.0,
        }
    };
    let (&last, turning) = l.chain.split_last().expect("a chain has its tip");
    let mut bends: Vec<Bend> = turning.iter().map(|&n| joint(n)).collect();
    // The way each joint folds: its farther range or, with both much alike,
    // the way it is bent at rest, which draws its two bones together.
    let fold: Vec<f32> = bends
        .iter()
        .enumerate()
        .map(|(k, b)| {
            let next = bends.get(k + 1).map_or(rest(last).translation, |n| n.at);
            let parts = b.at.dot(b.rest * b.hinge.cross(next)) > 0.0;
            let (up, down) = (b.high, -b.low);
            if up > 1.5 * down || (down <= 1.5 * up && !parts) {
                b.high
            } else {
                b.low
            }
        })
        .collect();
    // A leg folds each joint the way it folds farthest, by as much as it has
    // to shorten, and a little more in the air.
    let hip = base.transform_point(rest(turning[0]).translation);
    let short = 1.0 - goal.distance(hip) / l.sole.distance(l.hip).max(1e-6);
    let deep = (2.2 * short.max(0.0) + 0.15 * folded).min(0.9);
    for (k, (b, &n)) in bends.iter_mut().zip(turning).enumerate() {
        if k > 0 {
            b.ease = deep * fold[k];
        }
        match last_pose {
            // A standing leg bends on from where it was; one in the air from
            // its fold, or it could stay straight and fold only its foot.
            Some(p) if l.state.planted => b.take(p[n as usize].rotation),
            _ => b.bend = b.ease,
        }
    }
    let mut toe = joint(last);
    toe.bend = folded * 0.45 * toe.high;

    let normal = (turned.conjugate() * normal).normalize_or(Vec3::Y);
    // A standing foot keeps the way it was put down as the body turns on; a
    // lifted one comes round.
    let kept = wrap_angle(l.state.heading - gait.heading)
        * if l.state.planted {
            1.0
        } else {
            1.0 - smoothstep01(l.state.swing)
        };
    let rest_turn = {
        let mut q = Quat::IDENTITY;
        for &n in &l.chain {
            q *= rest(n).rotation;
        }
        let mut up = top;
        while up != NONE {
            q = rest(up).rotation * q;
            up = w.asset.nodes[up as usize].parent;
        }
        q
    };
    let paw = Paw {
        at: toe.at,
        rest: toe.rest,
        limit: limits.get(&(key, last)).copied(),
        sole: rest_turn.conjugate() * (l.sole - l.ankle),
        lies: unit(rotation_arc(Vec3::Y, normal) * quat_from_axis_angle(Vec3::Y, kept) * rest_turn),
        hangs: toe.local(),
        lifted: folded,
    };
    let off = bend(&mut bends, base, &paw, goal, length);
    let mut above = base.rotation;
    for (&n, b) in turning.iter().zip(&bends) {
        w.pose.nodes[n as usize].rotation = b.local();
        above = unit(above * b.local());
    }
    w.pose.nodes[last as usize].rotation = paw.turn(above).0;
    off
}
