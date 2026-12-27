//! `og.Gait`: a legged skeleton walks, trots and gallops by where its feet
//! fall. The game moves the entity; this reads how fast it goes and turns,
//! keeps each leg's phase, plants its foot on the ground ahead and holds it
//! there until its turn to step, then bends the legs (within their
//! og.JointLimit) from the body to the feet. No clip is played, so legs of
//! any length and number step as their own size asks.

use super::constraints::{Limits, resolve_bone};
use super::*;
use og_core::glam::Vec2;
use og_core::math::{atan2, cos, exp, pow, quat_from_axis_angle, sin, smoothstep01, wrap_angle};
use std::f32::consts::{PI, TAU};

const GRAVITY: f32 = 9.81;
/// How far the body pitches in a gallop, as a share of what two ends free of
/// each other would. Tuned.
const SWAY: f32 = 0.45;
/// How far the back bends either way in a gallop (radians). Tuned.
const GATHER: f32 = 0.2;
/// Seconds the measured speed, turn and ground settle over.
const SETTLE: f32 = 0.12;
/// And the ground in a gallop, as a share of the time a leg would take to
/// fall its own length. Tuned.
const FOLLOWS: f32 = 0.4;
/// How far off its place a standing foot is left, in leg lengths.
const LOOSE: f32 = 0.08;
/// The most a foot lands ahead of its place, or leaves behind it, in leg
/// lengths; legs that stand straight reach less far.
const HALF_STEP: f32 = 0.45;
/// And in a gallop, whose shoulders are high as the forefeet land. Tuned.
const HALF_BOUND: f32 = 0.41;
/// How much of its bones' whole length a standing leg stretches to before
/// the body comes down for it.
const STRAIGHT: f32 = 0.95;
/// How far strides count on the body coming down for a leg, in leg lengths:
/// half of what hips of walking mammals rise and fall by, 0.096 (Catavitello
/// et al. 2018).
const DIP: f32 = 0.05;
/// And in a gallop. Tuned.
const CROUCH: f32 = 0.1;
/// How far the neck nods either way at a walk and at a trot (radians), and in
/// a gallop for each leg length the shoulders rise. Horses' necks pitch
/// through 10 to 18, 9 and 14 degrees: lowest at a walk as both forefeet
/// stand, else in the middle of their stance (Dunbar et al. 2008; Equine Vet.
/// J. 48, S49, 2016).
const NODS: [f32; 3] = [0.15, 0.11, 2.0];
/// How much of that, and of the ground's slope, the head goes along with.
/// Tuned.
const GAZE: f32 = 0.4;
/// The most a joint of the neck turns for all this (radians).
const NECK: f32 = 0.35;
/// The most it comes down for one on even ground, or goes up; into a hollow or
/// down a step up to twice that.
const DEEP: f32 = 0.13;
/// How far through its swing a foot is over its place, a little early so its
/// leg has come round.
const ARRIVE: f32 = 0.88;
/// And in a gallop, whose body would leave a foot that waits there far ahead.
const REACHES: f32 = 0.96;
/// The share of a galloping swing a foot takes to gain its speed, and to lose
/// it. Between, it goes little faster than the body. Tuned.
const GAINS: f32 = 0.2;
/// How far through its swing a foot is whose time is up: it lands, or hangs
/// over a place its leg does not reach.
const OVER: f32 = 0.999;
/// How many stretches a lifted foot's way is drawn in.
const WAY: usize = 16;
/// How many stretches of the ground on that way it looks at.
pub(super) const PROBES: usize = 24;
/// How far the place a rising foot makes for moves, in leg lengths, before it
/// looks at the ground anew.
const STRAY: f32 = 0.04;
/// How much farther than its place it looks at the ground, in leg lengths, for
/// that to move on.
const SPARE: f32 = 0.15;
/// How far it moves before a falling foot does.
const HOLDS: f32 = 0.2;
/// How much farther out of its leg's reach that place gets, in leg lengths,
/// before it looks for a nearer one.
const SLIPS: f32 = 0.01;
/// In how many cuts a step that would not reach the ground is shortened.
const CUTS: usize = 6;
/// How short a standing leg folds, as a share of that length, before the body
/// goes up for it.
const FOLDED: f32 = 0.8;
/// How promptly the body comes down for a leg: how many times over it closes
/// the gap in the time a leg would take to fall its own length. Tuned: slower,
/// a foot on a stair is let go before its time; faster, the body jolts.
const GIVES: f32 = 6.0;
/// How fast a joint of a swinging leg turns at most (radians), in the time
/// its leg would take to fall its own length. Tuned by how late feet land and
/// how suddenly joints turn, not taken from measured animals.
const QUICK: f32 = 4.3;
/// How far short of straight a swinging knee without a limit stays (radians):
/// from straight on, a leg has to turn its joints far to shorten a little.
/// Tuned.
const TAUT: f32 = 0.45;
/// How far it is bent at least (radians), also one that stands straight at
/// rest. Tuned.
const KNEE: f32 = 0.2;
/// A foot aside from its way, over ground it has not seen, goes as high as that
/// passes within so many times as far. Tuned.
const BESIDE: f32 = 2.4;
/// How short a leg folds to pass over the ground, as a share of its reach:
/// over a crest its body goes up for it. Tuned.
const PASSES: f32 = 0.65;
/// The least time a step takes, in the time a leg would take to fall its own
/// length. Tuned.
const SWINGS: f32 = 0.6;
/// Seconds of its travel a foot stands short of a riser. Tuned.
const LIFTS: f32 = 0.02;
/// How far a joint of a lifting leg may open again in a tick (radians): a
/// deer turning on stairs swings its foot into the riser with none, and more
/// lets a leg shake. Tuned.
const OPENS: f32 = 0.08;
/// A joint without an og.JointLimit bends this far (radians), a leg's first
/// either way: one of two bones folds its knee past a right angle to step.
const FREE: f32 = 2.0;

/// A leg's bones, the same for every creature of a skeleton.
#[derive(Clone)]
struct Rig {
    /// The turning bones, from the body down, then the one that stands.
    chain: Arc<[u32]>,
    /// At rest in model space: its first joint and the last bone's.
    hip: Vec3,
    ankle: Vec3,
    /// How far its ankle comes from its first joint as it stands.
    whole: f32,
}

/// The skin, head and bones an og.Gait names for its neck.
type NeckKey = (u32, Str64, u32);

/// How a skeleton stands at rest, and the legs found on it so far by the
/// skin, foot, bone and length an og.GaitLeg names.
pub(super) struct Stance {
    /// In model space.
    rest: Arc<Vec<Trs>>,
    rigs: Vec<((u32, u32, Str64, u32), Rig)>,
    /// And the necks.
    necks: Vec<(NeckKey, Arc<[u32]>)>,
}

/// A leg as this tick finds it.
pub(super) struct Leg {
    pub entity: Entity,
    pub state: GaitLeg,
    /// Its step since it last lifted.
    pub step: Option<StepState>,
    rig: Rig,
    /// The lowest point under its last bone, at rest in model space.
    sole: Vec3,
    /// Its share of the cycle, 0..1, and how much that has yet to change as
    /// the pattern does.
    offset: f32,
    shifts: f32,
}

impl Leg {
    /// The most the body comes down for it with its ankle `below` its first
    /// joint: a share of the legs' `length`, and as much more as it stands
    /// lower than at rest, so a hollow lowers the body and a long stride does
    /// not.
    fn dips(&self, below: f32, length: f32) -> f32 {
        let lower = below - (self.rig.hip.y - self.rig.ankle.y);
        length * (DEEP + (lower / length).clamp(0.0, DEEP))
    }
}

/// Where a foot is this tick, how the ground there lies, and where it last
/// stood or, past half its way, lands.
struct Foothold {
    at: Vec3,
    normal: Vec3,
    rests: Vec3,
    /// In the air: how far its toes and heel are from its middle, how high it
    /// swings and how far on it is.
    flight: Option<[f32; 3]>,
    /// It lands this tick, its joints still held to turn no faster than in the
    /// air.
    lands: bool,
}

/// A creature's tick: what its gait and legs are, before and after it.
pub(super) struct Stride {
    pub gait: Gait,
    pub legs: Vec<Leg>,
    /// Its neck, from the trunk up, then its head; empty without.
    pub neck: Arc<[u32]>,
    /// Its rest pose in model space.
    pub rest: Arc<Vec<Trs>>,
    /// Whose colliders it does not stand on.
    pub body: Entity,
    /// Its cycles per second.
    pub rate: f32,
    /// Its feet that came down.
    pub lands: Vec<Footfall>,
    /// The ground could not be asked.
    pub failed: Option<Error>,
}

/// What the legs do together at a speed: the shares of a cycle a foot
/// stands, the left and right of the hindmost pair and of the others are
/// apart, and each pair follows the one behind it; and cycles per second.
struct Pace {
    stand: f32,
    apart: [f32; 2],
    lag: f32,
    rate: f32,
}

/// How much of the way a measured speed or turn closes in `dt` seconds.
pub(super) fn settles(dt: f32) -> f32 {
    1.0 - exp(-dt / SETTLE)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// A leg's stride and stance by its dynamic similarity to other animals
/// (Alexander and Jayes 1983): Froude number `fr`, leg length `l` (m),
/// `speed` (m/s), blended between the patterns of walk, trot and gallop by
/// `gait` 0..2 for `pairs` pairs of legs that reach `half` a stance (leg
/// lengths) either way.
fn pace(fr: f32, l: f32, speed: f32, gait: f32, pairs: usize, half: f32) -> Pace {
    // At a walk a foot stands most of its cycle, so short reach means short
    // strides; running takes off instead.
    let free = 2.3 * pow(fr.max(1e-4), 0.3) * l;
    let held = free.min(2.0 * half * l / 0.6);
    let stride = mix(held, free, gait.min(1.0)).max(1e-4);
    let run = (gait - 1.0).clamp(0.0, 1.0);
    // A foot cannot stand for longer than the leg reaches over it.
    let stand = (0.52 * pow(fr.max(1e-4), -0.14))
        .min(2.0 * half * l / stride)
        .clamp(0.2, 0.8);
    Pace {
        stand,
        // A transverse gallop. Dogs' hind and forefeet are 0.20 and 0.29
        // apart, and the first forefoot 0.37 behind the first hindfoot; 0.18,
        // 0.21 and 0.42 in their slow rotary one (from Maes et al. 2008).
        apart: [mix(0.5, 0.18, run), mix(0.5, 0.24, run)],
        lag: mix(mix(0.5 / pairs as f32, 0.5, gait.min(1.0)), 0.4, run),
        rate: speed / stride,
    }
}

/// The model-space transform of `w`'s node `n`, or of the model above it all.
pub(super) fn model(w: &Work, n: u32) -> Trs {
    if n == NONE {
        return Trs::IDENTITY;
    }
    let local = &w.pose.nodes[n as usize];
    match w.asset.nodes[n as usize].parent {
        NONE => *local,
        p => model(w, p).mul(local),
    }
}

impl Stance {
    pub(super) fn new(asset: &SkeletonAsset) -> Stance {
        Stance {
            rest: Arc::new(asset.model_space(&asset.rest_pose())),
            rigs: Vec::new(),
            necks: Vec::new(),
        }
    }

    pub(super) fn rest(&self) -> Arc<Vec<Trs>> {
        self.rest.clone()
    }

    /// The bones of `leg` of `w`, which has this skeleton.
    fn rig(&mut self, w: &Work, leg: &GaitLeg) -> Result<Rig> {
        let key = (w.skeleton.skin, leg.foot, leg.bone, leg.bones);
        if let Some((_, rig)) = self.rigs.iter().find(|(k, _)| *k == key) {
            return Ok(rig.clone());
        }
        let foot = resolve_bone(w, &leg.bone, leg.foot, "og.GaitLeg.foot")?;
        let chain = ik::chain(&w.asset, foot, leg.bones).ok_or_else(|| {
            invalid(format!(
                "og.GaitLeg: fewer than {} bones above '{}'",
                leg.bones, w.asset.nodes[foot as usize].name
            ))
        })?;
        let (hip, ankle) = (
            self.rest[chain[0] as usize].translation,
            self.rest[foot as usize].translation,
        );
        let bones = chain[1..].iter().map(|&n| w.asset.nodes[n as usize].rest);
        let bones: f32 = bones.map(|r| r.translation.length()).sum();
        let rig = Rig {
            chain: chain.into(),
            hip,
            ankle,
            whole: (STRAIGHT * bones).max(hip.distance(ankle)),
        };
        self.rigs.push((key, rig.clone()));
        Ok(rig)
    }

    /// The bones of `w`'s neck and its head, as `gait` names them.
    pub(super) fn neck(&mut self, w: &Work, gait: &Gait) -> Result<Arc<[u32]>> {
        if gait.head.as_str().is_empty() {
            return Ok(Arc::new([]));
        }
        let key = (w.skeleton.skin, gait.head, gait.neck);
        if let Some((_, neck)) = self.necks.iter().find(|(k, _)| *k == key) {
            return Ok(neck.clone());
        }
        let head = resolve_bone(w, &gait.head, 0, "og.Gait.head")?;
        let above = ik::chain(&w.asset, head, gait.neck + 1).ok_or_else(|| {
            invalid(format!(
                "og.Gait: no more than {} bones above '{}'",
                gait.neck, w.asset.nodes[head as usize].name
            ))
        })?;
        let neck: Arc<[u32]> = above[1..].into();
        self.necks.push((key, neck.clone()));
        Ok(neck)
    }

    /// Reads the legs of `w`'s gait and where they stand at rest.
    pub(super) fn legs(
        &mut self,
        w: &Work,
        found: &[(Entity, GaitLeg)],
        steps: &IdMap<u64, StepState>,
    ) -> Result<Vec<Leg>> {
        let leg = |&(entity, state): &(Entity, GaitLeg)| {
            let rig = self.rig(w, &state)?;
            Ok(Leg {
                entity,
                state,
                step: steps.get(&entity.to_bits()).copied(),
                sole: if state.sole == Vec3::ZERO {
                    rig.ankle.with_y(0.0)
                } else {
                    state.sole
                },
                rig,
                offset: 0.0,
                shifts: 0.0,
            })
        };
        found.iter().map(leg).collect()
    }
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
    /// How far it bends and swings at least and at most.
    low: [f32; 2],
    high: [f32; 2],
    /// How far it bends and swings now, how it is turned by the swing alone
    /// and by both, and the bend it rests at when the foot leaves it free.
    bend: f32,
    sway: f32,
    swayed: Quat,
    local: Quat,
    ease: f32,
    /// How stiffly it keeps to its ease and to no swing.
    stiff: [f32; 2],
}

impl Bend {
    /// Takes up a local rotation: its turn about the hinge and what is left
    /// about the side.
    fn take(&mut self, local: Quat) {
        let q = unit(self.rest.conjugate() * local);
        let v = Vec3::new(q.x, q.y, q.z);
        let half = |axis: Vec3| wrap_angle(2.0 * atan2(v.dot(axis), q.w));
        let bend = half(self.hinge).clamp(self.low[0], self.high[0]);
        self.turn(bend, half(self.side).clamp(self.low[1], self.high[1]));
    }

    /// Lets it turn no farther than `most` from how it is turned now.
    fn hold(&mut self, most: f32) {
        for (k, now) in [self.bend, self.sway].into_iter().enumerate() {
            self.low[k] = self.low[k].max(now - most);
            self.high[k] = self.high[k].min(now + most);
        }
    }

    /// Bends and swings it so far.
    fn turn(&mut self, bend: f32, sway: f32) {
        if sway.to_bits() != self.sway.to_bits() {
            self.swayed = self.rest * quat_from_axis_angle(self.side, sway);
        }
        (self.bend, self.sway) = (bend, sway);
        self.local = self.swayed * quat_from_axis_angle(self.hinge, bend);
    }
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
    /// How it was turned in the lowest bone, if it is held to turn no farther
    /// than so much from there (radians), and the cosine of half that.
    was: Option<(Quat, f32, f32)>,
}

impl Paw {
    /// Its local rotation under a bone turned `above`, and how freely it
    /// keeps its own way as that bone turns: not at all once at its limit.
    fn turn(&self, above: Quat) -> (Quat, f32) {
        let want = nlerp(self.lies, unit(above * self.hangs), self.lifted);
        let local = unit(above.conjugate() * want);
        let held = self.limit.map_or(local, |j| j.clamp(self.rest, local));
        let free = held.dot(local).abs() > 0.99999;
        if let Some((was, most, half)) = self.was
            && was.dot(held).abs() < half
        {
            let by = 2.0 * og_core::math::acos(was.dot(held).abs().min(1.0));
            if by > most {
                return (nlerp(was, held, most / by), 0.0);
            }
        }
        (held, if free { 1.0 - self.lifted } else { 0.0 })
    }
}

/// How much a joint's ease is worth against the foot's place, both as shares
/// of their whole: a leg gives up under a thousandth of its length to it.
const EASE: f32 = 3e-5;
/// How many times more it is worth in the air, where a leg folds its own way
/// and only passes near its foot's path.
const FOLD: f32 = 80.0;

/// And for a joint bent back beyond straight. Tuned.
const BACK: f32 = 30.0;

/// The most a joint turns in one step of the solution (radians).
const LEAP: f32 = 0.2;
/// The solution is close enough once no joint turns this far in a step
/// (radians): what is left then goes by its square, a ten-thousandth of the
/// leg.
const CLOSE: f32 = 0.01;
/// And of a leg in the air, which only passes near its foot's way. Tuned.
const NEAR: f32 = 0.025;

/// A turn a joint can make: how it pulls the foot, how stiffly it keeps to its
/// ease and how far that is, and the room it has.
struct Turn {
    pull: Vec3,
    stiff: f32,
    back: f32,
    low: f32,
    high: f32,
    by: f32,
    open: bool,
}

/// What a solution works in, kept for the next one: creatures are solved side
/// by side, and asking for memory makes them wait for each other.
#[derive(Default)]
struct Bench {
    joints: Vec<(Vec3, Vec3, Vec3)>,
    ahead: Vec<(Vec3, Vec3, Vec3)>,
    turns: Vec<Turn>,
    was: Vec<(f32, f32, Quat, Quat)>,
}

/// Bends a leg so its paw's sole comes to `target` within its joints'
/// ranges, each as near its `ease` as that leaves it (damped least squares
/// that never takes a step for the worse, so it goes on smoothly from where
/// the leg was). Answers what is left between the sole and `target`.
fn bend(
    bench: &mut Bench,
    bends: &mut [Bend],
    base: Trs,
    paw: &Paw,
    target: Vec3,
    size: f32,
    close: f32,
) -> Vec3 {
    // Where each joint is and its two axes in model space: into `joints`.
    // Answers what the foot turns about and what it lacks to `target`.
    let look = |bends: &[Bend], joints: &mut Vec<(Vec3, Vec3, Vec3)>| {
        joints.clear();
        let mut frame = base;
        for b in bends {
            let joint = frame.translation + frame.rotation * (b.at * frame.scale);
            let hinge = frame.rotation * (b.swayed * b.hinge);
            joints.push((joint, hinge, frame.rotation * (b.rest * b.side)));
            frame = Trs::new(joint, unit(frame.rotation * b.local), frame.scale);
        }
        let ankle = frame.translation + frame.rotation * (paw.at * frame.scale);
        let above = frame.rotation;
        let (local, free) = paw.turn(above);
        let sole = ankle + unit(above * local) * (paw.sole * base.scale);
        // A paw that keeps its own way is carried by its joint, one that
        // turns with the leg is swung whole.
        (sole.lerp(ankle, free), (target - sole) / size)
    };
    let cost = |bends: &[Bend], miss: Vec3| {
        let strain = |b: &Bend| {
            let bent = b.bend - b.ease;
            b.stiff[0] * bent * bent + b.stiff[1] * b.sway * b.sway
        };
        miss.length_squared() + bends.iter().map(strain).sum::<f32>()
    };
    let Bench {
        joints,
        ahead,
        turns,
        was,
    } = bench;
    let (mut end, mut miss) = look(bends, joints);
    let mut now = cost(bends, miss);
    let mut damp = 1e-5;
    for _ in 0..48 {
        turns.clear();
        for (b, &(at, hinge, side)) in bends.iter().zip(&*joints) {
            let arm = (end - at) / size;
            for (axis, stiff, x, ease, low, high) in [
                (hinge, b.stiff[0], b.bend, b.ease, b.low[0], b.high[0]),
                (side, b.stiff[1], b.sway, 0.0, b.low[1], b.high[1]),
            ] {
                turns.push(Turn {
                    pull: axis.cross(arm),
                    stiff,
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
        // No farther at once than the pull of a joint holds good for, or a leg
        // would leap to another way of standing on the same place.
        let far = turns.iter().map(|t| t.by.abs()).fold(LEAP, f32::max);
        was.clear();
        was.extend(bends.iter().map(|b| (b.bend, b.sway, b.swayed, b.local)));
        let mut most = 0.0f32;
        for (b, t) in bends.iter_mut().zip(turns.chunks(2)) {
            let (bent, swung) = (t[0].by * LEAP / far, t[1].by * LEAP / far);
            let bend = (b.bend + bent).clamp(b.low[0], b.high[0]);
            b.turn(bend, (b.sway + swung).clamp(b.low[1], b.high[1]));
            most = most.max(bent.abs()).max(swung.abs());
        }
        let next = look(bends, ahead);
        let then = cost(bends, next.1);
        if then <= now {
            (end, miss) = next;
            std::mem::swap(joints, ahead);
            now = then;
            damp = (damp * 0.2).max(1e-6);
            if most < close {
                break;
            }
        } else {
            for (b, &was) in bends.iter_mut().zip(&*was) {
                (b.bend, b.sway, b.swayed, b.local) = was;
            }
            damp *= 6.0;
            if damp > 1e4 {
                break;
            }
        }
    }
    miss * size
}

/// How high over its mean a foot carries its share of a body it bears for a
/// share `stand` of each cycle, `since` it landed (cycles); times gravity over
/// the square of the cycle's radians per second. It pushes by half a sine, as
/// much as it bears over a cycle, so what no foot pushes falls freely.
fn borne(since: f32, stand: f32) -> f32 {
    let middle = since - 0.5 * stand;
    let wave = |n: f32| {
        let off = 1.0 - 4.0 * n * n * stand * stand;
        let push = if off.abs() < 1e-3 {
            0.25 * PI
        } else {
            cos(PI * n * stand) / off
        };
        -2.0 * push * cos(TAU * n * middle) / (n * n)
    };
    (1..=6).map(|n| wave(n as f32)).sum()
}

/// What is left after `dt` seconds of the way `left` to go, taken up from the
/// `speed` it has, as a spring takes it that never swings over.
fn ease(left: f32, speed: &mut f32, pull: f32, dt: f32) -> f32 {
    let gone = exp(-pull * dt);
    let push = (*speed + pull * left) * dt;
    *speed = (*speed - pull * push) * gone;
    (left + push) * gone
}

/// How the body lies on the ground's slope.
fn lay(gait: &Gait) -> Quat {
    quat_from_axis_angle(Vec3::X, -0.85 * gait.lean.x)
        * quat_from_axis_angle(Vec3::Z, 0.6 * gait.lean.z)
}

/// How much of a gallop `gait` is.
fn gallop(gait: &Gait) -> f32 {
    (gait.pattern - 1.0).clamp(0.0, 1.0)
}

/// How far through its swing a foot is over its place.
fn arrive(gait: &Gait) -> f32 {
    mix(ARRIVE, REACHES, gallop(gait))
}

/// How far along its way a foot is, a share `t` of its time on.
fn gone(t: f32, run: f32) -> f32 {
    let end = t.min(1.0 - t);
    let near = if end < GAINS {
        0.5 * end * end / GAINS
    } else {
        end - 0.5 * GAINS
    } / (1.0 - GAINS);
    mix(
        smoothstep01(t),
        if t < 0.5 { near } else { 1.0 - near },
        run,
    )
}

/// A lifted foot's way from where it stood to where it lands, as points
/// along it and up.
struct Path {
    from: Vec3,
    along: Vec3,
    /// The arc it swings through over open ground, and the way it takes.
    arc: [Vec2; WAY + 1],
    way: Vec<Vec2>,
}

impl Path {
    /// The arc `lift` high, drawn taut over the ground it meets: whatever
    /// lies under the foot from heel to toe (`long` either side of its
    /// middle) as it passes, over the plane it is held to.
    fn over(from: Vec3, step: &StepState, long: f32, lift: f32, length: f32, run: f32) -> Path {
        let land = step.land;
        let to = (land - from).with_y(0.0);
        let (far, along) = (to.length(), to.try_normalize().unwrap_or(step.along));
        let plane = -step.normal.dot(along) / step.normal.y.max(0.2);
        let gap = step.gap;
        let probe = |k: usize| Vec2::new(k as f32 * gap - long, step.ground[k]);
        let mut arc = [Vec2::ZERO; WAY + 1];
        let mut way = Vec::with_capacity(WAY + 3);
        way.push(Vec2::new(0.0, from.y));
        let mut open = true;
        let gone: [f32; WAY + 1] = std::array::from_fn(|k| gone(k as f32 / WAY as f32, run));
        let mut first = 0;
        for k in 0..=WAY {
            let (s, up) = (gone[k], lift * sin(PI * k as f32 / WAY as f32));
            let level = mix(from.y, land.y, s);
            let at = Vec2::new(far * s, level + up);
            arc[k] = at;
            // It clears the stretches to the points beside it too, and an edge
            // lies anywhere between two probes.
            let back = far * gone[k.saturating_sub(1)] - long - gap;
            let on = far * gone[(k + 1).min(WAY)] + long + gap;
            while first <= PROBES && probe(first).x < back {
                first += 1;
            }
            let under = (first..=PROBES).map(probe).take_while(|p| p.x <= on);
            let high = under.fold(f32::NEG_INFINITY, |m, p| m.max(p.y - plane * (p.x - at.x)));
            let clear = (high + 0.6 * up).min(level + 0.6 * length);
            open &= clear <= at.y + 1e-3 * length;
            way.push(at.with_y(at.y.max(clear)));
        }
        way.push(Vec2::new(far, land.y));
        if open {
            way.clear();
            way.extend(arc);
        } else {
            // Taut: no point under the line between its neighbours.
            let mut taut: Vec<Vec2> = Vec::with_capacity(way.len());
            for p in way {
                while let [.., a, b] = taut[..]
                    && (b - a).perp_dot(p - a) >= 0.0
                {
                    taut.pop();
                }
                taut.push(p);
            }
            way = taut;
        }
        Path {
            from,
            along,
            arc,
            way,
        }
    }

    /// `at` as high as the way passes within `off` of it.
    fn beside(&self, at: Vec3, off: f32) -> Vec3 {
        let last = self.way[self.way.len() - 1].x;
        let x = (at - self.from).dot(self.along).clamp(0.0, last);
        let (back, on) = (x - off, x + off);
        let near = self
            .way
            .windows(2)
            .filter(|w| w[0].x <= on && back <= w[1].x);
        let y = near.map(|w| {
            let run = (w[1].x - w[0].x).max(1e-6);
            let high = |x: f32| mix(w[0].y, w[1].y, ((x - w[0].x) / run).clamp(0.0, 1.0));
            high(back).max(high(on))
        });
        at.with_y(y.fold(f32::NEG_INFINITY, f32::max))
    }

    /// Where the foot is, a share `t` of its time on: as far along its way
    /// as it would be along the arc.
    fn at(&self, t: f32) -> Vec3 {
        let run = |line: &[Vec2]| line.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
        let k = ((t * WAY as f32) as usize).min(WAY - 1);
        let part = t * WAY as f32 - k as f32;
        let gone = run(&self.arc[..=k]) + part * self.arc[k].distance(self.arc[k + 1]);
        let mut left = gone * run(&self.way) / run(&self.arc).max(1e-9);
        let mut at = self.way[0];
        for w in self.way.windows(2) {
            let side = w[0].distance(w[1]);
            at = w[0].lerp(w[1], (left / side.max(1e-9)).min(1.0));
            left -= side;
            if left <= 0.0 {
                break;
            }
        }
        (self.from + self.along * at.x).with_y(at.y)
    }
}

/// Takes `w` a tick on by its gait, one creature apart from another: steps
/// over the ground `rays` meet, level without, and bends on from `last_pose`.
pub(super) fn step(
    w: &mut Work,
    rays: Option<&GroundRay<'_>>,
    limits: &Limits,
    last_pose: Option<&[Trs]>,
) {
    let Some(mut stride) = w.stride.take() else {
        return;
    };
    let weight = stride.gait.weight.clamp(0.0, 1.0);
    if weight == 0.0 {
        stride.gait.started = false;
        for l in &mut stride.legs {
            l.state.planted = false;
            l.step = None;
        }
        w.stride = Some(stride);
        return;
    }
    let found = (weight < 1.0).then(|| w.pose.nodes.clone());
    match walk(w, &mut stride, rays) {
        Ok((feet, start)) => pose(w, &mut stride, feet, limits, last_pose.filter(|_| !start)),
        Err(e) => stride.failed = Some(e),
    }
    for (to, from) in w.pose.nodes.iter_mut().zip(found.iter().flatten()) {
        to.translation = from.translation.lerp(to.translation, weight);
        to.rotation = og_core::math::quat_slerp(from.rotation, to.rotation, weight);
    }
    w.stride = Some(stride);
}

/// Advances the gait: how `w` moved, which feet lift and land, and where each
/// is; and whether it starts here rather than going on.
fn walk(
    w: &Work,
    stride: &mut Stride,
    rays: Option<&GroundRay<'_>>,
) -> Result<(Vec<Foothold>, bool)> {
    let body = stride.body;
    let mut gait = stride.gait;
    let legs = &mut stride.legs;
    let dt = w.step;
    let frame = w.world_matrix();
    let (scale, turn, origin) = frame.to_scale_rotation_translation();
    let size = scale.y.abs().max(1e-6);
    let forward = turn * Vec3::Z;
    let heading = atan2(forward.x, forward.z);
    let model_length = legs
        .iter()
        .map(|l| l.rig.hip.y - l.sole.y)
        .sum::<f32>()
        .max(1e-4)
        / legs.len() as f32;
    let length = model_length * size;

    // How the entity moved. A jump farther than its legs could take it is a
    // placement, not a step.
    let moved = origin - gait.place;
    let start = !gait.started || moved.length() > (60.0 * length * dt).max(length);
    // How fast its way bends, as far as it turns along (radians a second).
    let mut veer = 0.0;
    if start {
        gait = Gait {
            started: true,
            velocity: Vec3::ZERO,
            turn: 0.0,
            phase: 0.0,
            pattern: 0.0,
            lean: Vec3::ZERO,
            sink: 0.0,
            sinks: 0.0,
            climbs: 0.0,
            ..gait
        };
    } else if dt > 0.0 {
        let k = settles(dt);
        let was = gait.velocity;
        gait.velocity += (moved / dt - was) * k;
        gait.turn += (wrap_angle(heading - gait.heading) / dt - gait.turn) * k;
        let (a, b) = (was.with_y(0.0), gait.velocity.with_y(0.0));
        let veers = atan2(a.cross(b).y, a.dot(b)) / dt;
        veer = veers.clamp(gait.turn.min(0.0), gait.turn.max(0.0));
    }
    gait.place = origin;
    gait.heading = heading;
    // Settling, it comes round as late as that takes.
    let velocity = quat_from_axis_angle(Vec3::Y, veer * SETTLE) * gait.velocity.with_y(0.0);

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
    // A hip that comes down for a stride reaches this far.
    let reach = legs.iter().map(|l| {
        let dip = mix(DIP, CROUCH, gallop(&gait));
        let high = l.rig.hip.y - l.rig.ankle.y - dip * model_length;
        (l.rig.whole * l.rig.whole - high * high).max(0.0).sqrt() / model_length
    });
    let most = mix(HALF_STEP, HALF_BOUND, gallop(&gait));
    let half = reach.fold(most, f32::min).max(0.15);
    let p = pace(froude, length, speed, gait.pattern, rows, half);
    let change = p.rate.max(1.0) * 0.8;
    gait.pattern += (wanted - gait.pattern).clamp(-change * dt, change * dt);
    // How long the pattern goes on changing.
    let shifting = (wanted - gait.pattern).abs() / change;
    let then = pace(froude, length, speed, wanted, rows, half);
    for (l, &r) in legs.iter_mut().zip(&rank) {
        let right = if l.sole.x < 0.0 { 1.0 } else { 0.0 };
        let offset = |p: &Pace| right * p.apart[r.min(1)] + r as f32 * p.lag;
        l.offset = offset(&p);
        l.shifts = offset(&then) - l.offset;
    }

    let flat = forward.with_y(0.0).normalize_or(Vec3::Z);
    let left = Vec3::Y.cross(flat);
    let rises = |a: f32| sin(a) / cos(a);
    // How fast the ground under the body rises along x and z. A place far
    // ahead uphill is looked for from above it, not from inside the hill.
    let hill = flat * rises(gait.lean.x) + left * rises(gait.lean.z);
    let ground = |at: Vec3| -> Result<(Vec3, Vec3)> {
        let hit = match rays {
            Some(cast) => cast(
                at.with_y(origin.y + length + (at - origin).dot(hill)),
                -Vec3::Y,
                2.5 * length,
                body,
            )?,
            None => None,
        };
        Ok(hit.map_or((at.with_y(origin.y), Vec3::Y), |h| (h.point, h.normal)))
    };
    // From the middle of a foot to its toes.
    let toes =
        |l: &Leg| (2.0 * (l.sole - l.rig.ankle).with_y(0.0).length() * size).max(0.05 * length);
    // Where a foot put down about `at` stands: back from anything too steep
    // for its toes or heel to lie on, such as the next stair, or from an edge
    // it would hang over.
    let stand = |l: &Leg, at: Vec3| -> Result<(Vec3, Vec3)> {
        let long = toes(l);
        let side = left * 0.5;
        let level = ground(at)?;
        let (mut back, mut walls) = (Vec3::ZERO, 0.0);
        // A running foot leaves itself room to lift before what is ahead.
        let room = long + LIFTS * velocity.length();
        for (corner, long) in [
            (flat + side, room),
            (flat - side, room),
            (side - flat, long),
            (-side - flat, long),
        ] {
            let rises =
                |far: f32| -> Result<f32> { Ok(ground(at + corner * far)?.0.y - level.0.y) };
            let there = rises(long)?;
            if there.abs() <= toes(l) {
                continue;
            }
            let (mut clear, mut edge) = (0.0, long);
            for _ in 0..5 {
                let half = 0.5 * (clear + edge);
                if rises(half)? * there.signum() > toes(l) {
                    edge = half;
                } else {
                    clear = half;
                }
            }
            // Over an edge down it needs but half of its toes or heel to stand.
            let need = if there > 0.0 { long } else { 0.5 * toes(l) };
            if clear < need {
                back -= corner * (need - clear);
                walls += 1.0;
            }
        }
        if walls > 0.0 {
            return ground(at + back / walls);
        }
        Ok(level)
    };
    // Where a leg's foot would stand `ahead` seconds on: under its hip, and on
    // a slope halfway from there to where the ground faces the hip, so the
    // lower feet are not left out of reach.
    let turns = gait.turn;
    let shift = |lean: Vec3| Vec3::new(sin(lean.z), 0.0, sin(lean.x)) * 0.5 * model_length;
    let uphill = std::cell::Cell::new(shift(gait.lean));
    let place = |l: &Leg, ahead: f32| {
        let turned = quat_from_axis_angle(Vec3::Y, turns * ahead);
        // The chord of the arc it goes on along.
        let half = 0.5 * veer * ahead;
        let short = if half.abs() < 1e-3 {
            1.0
        } else {
            sin(half) / half
        };
        let goes = quat_from_axis_angle(Vec3::Y, half) * velocity * (short * ahead);
        origin + goes + turned * frame.transform_vector3(l.sole + uphill.get())
    };

    // The ground the body stands over: its height and slopes. A galloping one
    // looks as far ahead as it settles late, to be up a rise with its feet.
    let run = gallop(&gait);
    let settle = mix(SETTLE, FOLLOWS * (length / GRAVITY).sqrt(), run);
    let n = legs.len() as f32;
    let lies = || -> Result<Vec3> {
        let mut under = Vec::with_capacity(legs.len());
        for l in legs.iter() {
            under.push(ground(place(l, run * settle))?.0);
        }
        let middle = under.iter().sum::<Vec3>() / n;
        // The plane nearest to them, found along both at once: in a turn they
        // lie askew, and a slope ahead would pass for one to the side.
        let (mut rise, mut run, mut skew) = (Vec2::ZERO, Vec2::ZERO, 0.0);
        for u in &under {
            let off = *u - middle;
            let along = Vec2::new(off.dot(flat), off.dot(left));
            rise += along * off.y;
            run += along * along;
            skew += along.x * along.y;
        }
        let whole = run.x * run.y - skew * skew;
        let slope = if whole > 1e-3 * run.x * run.y {
            let x = rise.x * run.y - rise.y * skew;
            let z = rise.y * run.x - rise.x * skew;
            Vec2::new(x, z) / whole
        } else {
            // Legs in one line tell only how it rises along that.
            rise / run.max(Vec2::splat(1e-8))
        };
        Ok(Vec3::new(
            atan2(slope.x, 1.0),
            (middle.y - origin.y) / size,
            atan2(slope.y, 1.0),
        ))
    };
    let mut lean = lies()?;
    if start {
        // Its feet stand uphill by the slope they find there, so it sets them
        // down where that has settled, or it would rise off them at once.
        for _ in 0..3 {
            uphill.set(shift(lean));
            lean = lies()?;
        }
    }
    let uphill = uphill.get();
    let climb = velocity.dot(flat) * rises(gait.lean.x) + velocity.dot(left) * rises(gait.lean.z);
    if start {
        gait.lean = lean;
    } else {
        // The body keeps its height in the world and climbs with its slope,
        // so an entity that is set a whole stair up at once does not jolt it.
        // It never sets off or stops at once, however suddenly the ground rises.
        gait.lean.y += ((1.0 - run) * climb * dt - moved.y) / size;
        let left = gait.lean.y - lean.y;
        gait.lean += (lean - gait.lean) * (1.0 - exp(-dt / settle));
        let left = ease(left, &mut gait.climbs, 2.0 / settle, dt);
        gait.lean.y = lean.y + left;
    }

    // Steps: cycles go on while the entity moves or a foot stands off its
    // place, and never slower than a leg of its length swings.
    let slowest = 0.5 * (GRAVITY / length).sqrt() / TAU;
    let going = froude > 6e-4;
    let loose = |l: &Leg| (l.state.at - place(l, 0.0)).with_y(0.0).length() > LOOSE * length;
    let busy = going || legs.iter().any(|l| !l.state.planted || loose(l));
    // One that stands may still lose its ground this tick, and step.
    let rate = p.rate.max(slowest);
    if busy {
        gait.phase += rate * dt;
    }
    gait.phase -= gait.phase.floor();
    gait.stand = p.stand;

    // How long a leg takes over a share of its cycle.
    let lasts = |l: &Leg, share: f32| {
        let quick = rate * shifting - l.shifts;
        if share < quick {
            share * shifting / quick
        } else {
            (share + l.shifts) / rate
        }
    };
    let half_stance = 0.5 * p.stand * velocity.length() / rate;
    // From where a leg's sole is at rest under the body to its first joint,
    // less its ankle's height over that sole.
    let pivot = legs.iter().map(|l| l.rig.hip).sum::<Vec3>() / n;
    let (tilt, high) = (lay(&gait), gait.lean.y);
    let hang = |l: &Leg| {
        let hip = pivot + tilt * (l.rig.hip - pivot) + Vec3::Y * high;
        let from = frame.transform_vector3(hip - (l.rig.ankle - l.sole));
        from - frame.transform_vector3(l.sole + uphill)
    };
    let mut feet = Vec::with_capacity(legs.len());
    for i in 0..legs.len() {
        let phase = (gait.phase - legs[i].offset).rem_euclid(1.0);
        if start {
            let (at, _) = ground(place(&legs[i], 0.0))?;
            let s = &mut legs[i].state;
            (s.at, s.planted, s.swing, s.heading) = (at, true, 0.0, heading);
            legs[i].step = None;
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
                legs[i].step = None;
            }
        }
        let hung = !legs[i].state.planted && legs[i].state.swing >= OVER;
        if hung && (0.0..0.6).contains(&airborne) {
            let at = match &legs[i].step {
                Some(step) => step.foot,
                None => stand(&legs[i], place(&legs[i], 0.0))?.0,
            };
            let s = &mut legs[i].state;
            (s.at, s.swing) = (at, 0.0);
            legs[i].step = None;
        }
        let l = &legs[i];
        let (at, normal, rests);
        let mut flight = None;
        if l.state.planted {
            at = l.state.at;
            rests = at;
            normal = match &l.step {
                Some(step) => step.normal,
                None => ground(at)?.1,
            };
        } else {
            // Down again as its part of the cycle ends, also when it was let
            // go before that began.
            let early = phase > 0.5 * p.stand && l.state.swing < arrive(&gait);
            let left = if airborne >= 0.0 {
                lasts(l, (1.0 - airborne) * (1.0 - p.stand))
            } else if early {
                lasts(l, 1.0 - phase)
            } else {
                0.0
            };
            // One that lifted late, as the pattern changed under it or its leg
            // did not reach, still takes its time.
            let least = SWINGS * (1.0 - l.state.swing) * (length / GRAVITY).sqrt();
            let left = left.max(least);
            let t = if left <= dt {
                1.0
            } else {
                l.state.swing + (1.0 - l.state.swing) * dt / left
            };
            // It comes down as far ahead as it is left behind when it lifts.
            let lifts = if airborne >= 0.0 || early {
                left + p.stand / rate
            } else {
                left.max((p.stand - phase) / rate)
            };
            let ahead = if going { 0.5 * (left + lifts) } else { left };
            let here = place(l, left);
            let step = (place(l, ahead) - here).clamp_length_max(half * length);
            // A step its leg would not reach the ground at, such as into a
            // hollow, is cut short to where it does.
            let hip = here + hang(l);
            let lacks = |foot: Vec3| {
                let to = hip + Vec3::Y * climb * left - foot;
                let long = l.rig.whole * size;
                let high = (long * long - to.with_y(0.0).length_squared())
                    .max(0.0)
                    .sqrt();
                to.y - high - l.dips(to.y / size, model_length) * size
            };
            // It keeps to the place it makes for until that moves away or
            // farther out of its leg's reach than it was, and holds to it more
            // as it comes down, or it would hop to another stair at the last
            // moment.
            let wish = here + step;
            let apart = |a: Vec3, b: Vec3| (a - b).with_y(0.0).length() / length;
            let falls = l.state.swing > 0.5;
            let kept = l.step.filter(|s| {
                let far = if falls { HOLDS } else { STRAY };
                apart(s.wish, wish) <= far && lacks(s.land) <= s.lack.max(0.0) + SLIPS * length
            });
            let lift = length * (0.07 + 0.09 * (froude * 0.4).min(1.0));
            let (mut from, mut t) = (l.state.at, t);
            let step = match kept {
                Some(kept) => kept,
                None => {
                    let (mut land, mut slant) = stand(l, wish)?;
                    let mut least = lacks(land);
                    for cut in 1..=CUTS {
                        if least <= 0.0 {
                            break;
                        }
                        let (near, tilt) =
                            stand(l, here + step * (1.0 - cut as f32 / CUTS as f32))?;
                        if lacks(near) < least {
                            (land, slant, least) = (near, tilt, lacks(near));
                        }
                    }
                    // Coming down for another place, it steps anew from where
                    // it hovers.
                    let turns = |s: &StepState| falls && apart(s.land, land) > STRAY;
                    if let Some(old) = l.step.filter(turns) {
                        from = old.foot;
                        t = 0.0;
                    }
                    let to = (land - from).with_y(0.0);
                    let long = toes(l);
                    // It has seen the ground on its way to a place beside the
                    // one it made for.
                    let seen = l.step.filter(|s| {
                        from == l.state.at
                            && to.dot(s.along) > 0.0
                            && to.cross(s.along).length() <= STRAY * length
                            && to.length() + 2.0 * long <= PROBES as f32 * s.gap
                    });
                    let (along, gap, heights) = match seen {
                        Some(s) => (s.along, s.gap, s.ground),
                        None => {
                            let along = to.try_normalize().unwrap_or(flat);
                            let gap = (to.length() + 2.0 * long + SPARE * length) / PROBES as f32;
                            let mut heights = [0.0; PROBES + 1];
                            for (k, high) in heights.iter_mut().enumerate() {
                                *high = ground(from + along * (k as f32 * gap - long))?.0.y;
                            }
                            (along, gap, heights)
                        }
                    };
                    StepState {
                        wish,
                        land,
                        normal: slant,
                        lack: least,
                        along,
                        gap,
                        ground: heights,
                        foot: from,
                        comes: l.step.map_or(Vec3::ZERO, |s| s.comes),
                    }
                }
            };
            let land = step.land;
            normal = step.normal;
            rests = if t < 0.5 { from } else { land };
            // Whether it lands as its time is up shows as its leg is bent.
            at = from;
            flight = Some([toes(l), lift, (t / arrive(&gait)).min(1.0)]);
            let s = &mut legs[i].state;
            (s.at, s.swing) = (from, t.min(OVER));
            legs[i].step = Some(step);
        }
        feet.push(Foothold {
            at,
            normal,
            rests,
            flight,
            lands: false,
        });
    }
    (stride.gait, stride.rate) = (gait, p.rate);
    Ok((feet, start))
}

/// Poses the body over `feet` and the legs down to them, bending on from
/// `last_pose`.
fn pose(
    w: &mut Work,
    stride: &mut Stride,
    mut feet: Vec<Foothold>,
    limits: &Limits,
    last_pose: Option<&[Trs]>,
) {
    let Stride {
        gait,
        legs,
        neck,
        rest,
        rate,
        lands: landed,
        ..
    } = stride;
    let last_pose = last_pose.filter(|p| p.len() == w.pose.nodes.len());
    let frame = w.world_matrix();
    let inverse = frame.inverse();
    let (scale, turned, _) = frame.to_scale_rotation_translation();
    let size = scale.y.abs().max(1e-6);
    let n = legs.len() as f32;
    let length = legs.iter().map(|l| l.rig.hip.y - l.sole.y).sum::<f32>() / n;
    let pivot = legs.iter().map(|l| l.rig.hip).sum::<Vec3>() / n;
    let speed = gait.velocity.with_y(0.0).length();
    let froude = speed * speed / (GRAVITY * length * size);
    let moving = (froude * 8.0).min(1.0);

    // The body: along the ground's slope, and lowest as its legs spring under
    // it (twice a cycle at a trot; once in a gallop, which rocks and bends
    // the back instead). At a walk it rides over its legs.
    let run = gallop(gait);
    let carried = TAU * (gait.phase - 0.5 * gait.stand);
    let bob = -(1.0 - run) * cos(2.0 * carried) * 0.022 * gait.pattern.min(1.0);
    // In a gallop each end of the body rides on its own legs.
    let (hind, fore) = ends(legs);
    let ahead = |l: &Leg| l.rig.hip.z > 0.5 * (hind + fore);
    let ride = |end: bool| {
        let (mut sum, mut count) = (0.0, 0.0f32);
        for l in legs.iter().filter(|l| ahead(l) == end) {
            sum += borne(gait.phase - l.offset, gait.stand);
            count += 1.0;
        }
        let turn = TAU * rate.max(1.0);
        run * sum / count.max(1.0) * GRAVITY / (turn * turn * size)
    };
    let (back, front) = if run > 0.0 {
        (ride(false), ride(true))
    } else {
        (0.0, 0.0)
    };
    let rock = -SWAY * atan2(front - back, (fore - hind).max(1e-4));
    let tilt = quat_from_axis_angle(Vec3::X, rock) * lay(gait);
    let rise = gait.lean.y + (length * bob + 0.5 * (back + front)) * moving;
    // Where the feet in the air are on their ways.
    let ways: Vec<Option<Path>> = legs
        .iter()
        .zip(&mut feet)
        .map(|(l, f)| {
            let ([long, lift, t], step) = f.flight.zip(l.step.as_ref())?;
            let way = Path::over(l.state.at, step, long, lift, length * size, run);
            f.at = way.at(t);
            Some(way)
        })
        .collect();
    // How promptly the body gives way, in shares of the gap a second; and how
    // far it goes on, and a foot through its swing, in the time that takes.
    let slow = (length * size / GRAVITY).sqrt() * (1.0 + run);
    let gives = mix(GIVES, 2.0, run) / slow;
    let goes = inverse.transform_vector3(gait.velocity) / gives;
    let swings = rate.max(1.0) / (gives * (1.0 - gait.stand).max(0.1));
    // It stands at its described height, and comes down only as far as a leg
    // stretched from hip to foot needs: most as its feet are farthest apart.
    // Over a crest it goes up for a leg that would be folded up under it.
    // A foot in the air stops asking as it lifts and asks again as it lands,
    // so the body never drops at once.
    let asks = legs.iter().zip(&feet).zip(&ways).map(|((l, f), way)| {
        let hip = pivot + Vec3::Y * rise + tilt * (l.rig.hip - pivot);
        let ankle = inverse.transform_point3(f.rests) + (l.rig.ankle - l.sole);
        let to = hip - ankle;
        let away = to.with_y(0.0).length_squared();
        let over = |long: f32| (long * long - away).max(0.0).sqrt();
        let stands = if l.state.planted {
            1.0
        } else {
            1.0 - smoothstep01((3.0 * l.state.swing.min(1.0 - l.state.swing)).min(1.0))
        };
        let down = (to.y - over(l.rig.whole)).clamp(0.0, l.dips(to.y, length));
        let up = (over(FOLDED * l.rig.whole) - to.y).clamp(0.0, DEEP * length);
        // How far it goes up for this foot to pass `at` under `hip`: now, and
        // where both will be once it has.
        let passes = |hip: Vec3, at: Vec3| {
            let to = hip - inverse.transform_point3(at) - (l.rig.ankle - l.sole);
            let least = PASSES * l.rig.whole;
            let least = (least * least - to.with_y(0.0).length_squared()).max(0.0);
            (least.sqrt() - to.y).clamp(0.0, DEEP * length)
        };
        let passes = match (f.flight, way) {
            (Some([.., t]), Some(way)) => {
                passes(hip, f.at).max(passes(hip + goes, way.at((t + swings).min(1.0))))
            }
            _ => 0.0,
        };
        Vec2::new(down * stands, (up * stands).max(passes))
    });
    // Their largest, rounded where two are alike.
    let most = asks.fold(Vec2::ZERO, |sum, a| {
        sum + Vec2::new(pow(a.x, 6.0), pow(a.y, 6.0))
    });
    let ask = pow(most.x, 1.0 / 6.0) - pow(most.y, 1.0 / 6.0);
    // It gives way promptly and comes back as slowly as its legs would swing,
    // so it stays low over a run of quick steps instead of dropping at each,
    // and never sets off or stops at once. In a gallop it keeps one height
    // over a whole cycle, to fall freely.
    let prompt = ask > gait.sink.max(0.0) || ask < gait.sink.min(0.0);
    let pull = if prompt { gives } else { 2.0 / slow };
    // Where it starts it is there at once: eased there, it would come down
    // while it stands.
    if last_pose.is_none() {
        gait.sink = ask;
    }
    gait.sink = ask + ease(gait.sink - ask, &mut gait.sinks, pull, w.step);
    let rise = Vec3::Y * (rise - gait.sink);
    let root = {
        let mut top = legs[0].rig.chain[0];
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
    let parent = |l: &Leg| w.asset.nodes[l.rig.chain[0] as usize].parent;
    let by = |a: &&Leg, b: &&Leg| a.sole.z.total_cmp(&b.sole.z);
    let outer = (legs.iter().min_by(by), legs.iter().max_by(by));
    if let (Some(hind), Some(fore)) = outer {
        let (last, mut at) = (parent(hind), parent(fore));
        let mut back = Vec::new();
        while at != NONE && at != last {
            back.push(at);
            at = w.asset.nodes[at as usize].parent;
        }
        if at == last && !back.is_empty() {
            let share = 1.0 / back.len() as f32;
            let into = (gait.turn * 0.12).clamp(-0.3, 0.3) * share;
            // Bent most as the hind feet come down, straight as they leave.
            let gather = run * cos(TAU * (gait.phase - 0.5 * gait.stand)) * GATHER * share;
            let level = middles(w, legs);
            for &b in &back {
                let node = &mut w.pose.nodes[b as usize];
                node.rotation = unit(
                    quat_from_axis_angle(Vec3::Y, into)
                        * quat_from_axis_angle(Vec3::X, gather)
                        * node.rotation,
                );
            }
            if gather != 0.0 {
                // Both ends of the body stay as high as they ride.
                let pitch = |ends: [Vec3; 2]| {
                    let to = ends[1] - ends[0];
                    atan2(to.y, to.z)
                };
                let turn = pitch(middles(w, legs)) - pitch(level);
                let node = &mut w.pose.nodes[root as usize];
                node.rotation = unit(quat_from_axis_angle(Vec3::X, turn) * node.rotation);
                let now = middles(w, legs);
                let node = &mut w.pose.nodes[root as usize];
                node.translation += 0.5 * (level[0] + level[1] - now[0] - now[1]);
            }
        }
    }

    let bases: Vec<Trs> = legs.iter().map(|l| model(w, parent(l))).collect();
    // The forefeet are in the middle of their stance twice a cycle.
    let first = legs.iter().find(|l| ahead(l)).map_or(0.0, |l| l.offset);
    let stands = cos(2.0 * (carried - TAU * first));
    let paced = mix(-NODS[0], NODS[1], gait.pattern.min(1.0)) * (1.0 - run) * stands;
    let nod = (paced - NODS[2] * front / length) * moving;
    carry(w, gait, neck, rest, nod);
    let mut bench = Bench::default();
    let none = BTreeMap::new();
    let limits = limits.get(&w.entity.to_bits()).unwrap_or(&none);
    let feet = legs.iter_mut().zip(&feet).zip(ways).zip(&bases);
    for (i, (((l, f), way), &base)) in feet.enumerate() {
        let ground = (&frame, &inverse);
        let mut stands = |l: &Leg, f: &Foothold, way| {
            plant(
                &mut bench, w, gait, l, limits, rest, base, f, way, ground, turned, size, length,
                last_pose,
            )
        };
        // Its time up, a foot lands if its leg can stand there now. It may not
        // reach yet, as on the outside of a turn or over a hollow: then it
        // hangs over its place until the body brings it, or its next step
        // comes.
        let (hangs, mut lands) = (l.state, None);
        if !l.state.planted && l.state.swing >= OVER {
            let s = &mut l.state;
            (s.at, s.planted, s.swing, s.heading) = (f.rests, true, 0.0, gait.heading);
            let foot = Foothold {
                at: f.rests,
                normal: f.normal,
                rests: f.rests,
                flight: None,
                lands: true,
            };
            lands = Some(stands(l, &foot, None)).filter(|o| o.length() <= 0.004 * length);
            if lands.is_none() {
                l.state = hangs;
            }
        }
        let comes_down = lands.is_some();
        let off = match lands {
            Some(off) => off,
            None => stands(l, f, way),
        };
        let was = l.state.error;
        l.state.error = off.length() * size;
        // A foot left behind or ever farther out of its leg's reach is let go
        // where it is rather than dragged.
        let off = frame.transform_vector3(off);
        if let Some(step) = &mut l.step {
            let foot = f.at - off;
            // One on the ground that waits for its time keeps the speed it came
            // down with.
            if w.step > 0.0 && (step.foot - f.rests).dot(f.normal) > 0.004 * length * size {
                step.comes = (foot - step.foot) / w.step;
            }
            step.foot = foot;
            if comes_down {
                landed.push(Footfall {
                    walker: w.entity,
                    foot: i as u32 + 1,
                    point: f.rests,
                    normal: f.normal,
                    velocity: step.comes,
                    reach: 0.25 * length * size,
                });
            }
        }
        let arm = frame.transform_vector3(l.sole);
        let goes = gait.velocity + (Vec3::Y * gait.turn).cross(arm);
        let leaves = off.dot(goes) < 0.0 || l.state.error > was;
        if l.state.planted && leaves && l.state.error > 0.004 * length * size {
            let s = &mut l.state;
            (s.at, s.planted, s.swing) = (s.at - off, false, 0.0);
            l.step = None;
        }
    }
}

/// Turns `w`'s `neck` and the head at its end against its trunk's pitch, and
/// nods the neck by `nod`.
fn carry(w: &mut Work, gait: &Gait, neck: &[u32], rest: &[Trs], nod: f32) {
    let Some((&head, bones)) = neck.split_last() else {
        return;
    };
    // How far a turn takes what faces ahead down.
    let falls = |turn: Quat| {
        let ahead = turn * Vec3::Z;
        atan2(-ahead.y, ahead.with_y(0.0).length())
    };
    let trunk = w.asset.nodes[neck[0] as usize].parent;
    let trunk = falls(model(w, trunk).rotation * rest[trunk as usize].rotation.conjugate());
    let level = GAZE * falls(lay(gait));
    let mut turn = |node: u32, by: f32| {
        let above = model(w, w.asset.nodes[node as usize].parent).rotation;
        let by = by.clamp(-NECK, NECK);
        let node = &mut w.pose.nodes[node as usize];
        node.rotation = unit(quat_from_axis_angle(above.conjugate() * Vec3::X, by) * node.rotation);
        by
    };
    let share = (level + nod - trunk) / (bones.len() as f32).max(1.0);
    let now = bones.iter().fold(trunk, |now, &b| now + turn(b, share));
    turn(head, level + GAZE * nod - now);
}

/// The middle of the first joints of `w`'s hinder legs and of its fore ones.
fn middles(w: &Work, legs: &[Leg]) -> [Vec3; 2] {
    let (hind, fore) = ends(legs);
    let mut sums = [(Vec3::ZERO, 0.0f32); 2];
    for l in legs {
        let sum = &mut sums[usize::from(l.rig.hip.z > 0.5 * (hind + fore))];
        sum.0 += model(w, l.rig.chain[0]).translation;
        sum.1 += 1.0;
    }
    sums.map(|(sum, count)| sum / count.max(1.0))
}

/// How far along the body its hindmost and foremost first joints are.
fn ends(legs: &[Leg]) -> (f32, f32) {
    legs.iter().fold((f32::MAX, f32::MIN), |(a, b), l| {
        (a.min(l.rig.hip.z), b.max(l.rig.hip.z))
    })
}

/// Bends one leg from its rest to stand its sole on `foot`.
#[allow(clippy::too_many_arguments)]
fn plant(
    bench: &mut Bench,
    w: &mut Work,
    gait: &Gait,
    l: &Leg,
    limits: &BTreeMap<u32, JointLimit>,
    stance: &[Trs],
    base: Trs,
    foot: &Foothold,
    way: Option<Path>,
    (frame, inverse): (&Mat4, &Mat4),
    turned: Quat,
    size: f32,
    length: f32,
    last_pose: Option<&[Trs]>,
) -> Vec3 {
    let goal = inverse.transform_point3(foot.at);
    let folded = if l.state.planted {
        0.0
    } else {
        let up = sin(PI * l.state.swing);
        up * up
    };
    let lifts = !l.state.planted && l.state.swing < 0.5;
    let rest = |node: u32| w.asset.nodes[node as usize].rest;
    let down = (l.sole - l.rig.hip).normalize_or(-Vec3::Y);
    let joint = |node: u32| {
        // A hinge without a limit bends across the way the creature faces.
        let r = rest(node);
        let to_model = stance[node as usize].rotation;
        let limit = limits.get(&node);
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
            low: [low, -swing],
            high: [high, swing],
            bend: 0.0,
            sway: 0.0,
            swayed: r.rotation,
            local: r.rotation,
            ease: 0.0,
            stiff: [high - low, 2.0 * swing]
                .map(|room| EASE * (1.0 + FOLD * folded) / (room * room).max(1e-4)),
        }
    };
    let (&last, turning) = l.rig.chain.split_last().expect("a chain has its tip");
    let mut bends: Vec<Bend> = turning.iter().map(|&n| joint(n)).collect();
    // The way each joint folds: its farther range or, with both much alike,
    // the way it is bent at rest, which draws its two bones together.
    let fold: Vec<f32> = bends
        .iter()
        .enumerate()
        .map(|(k, b)| {
            let next = bends.get(k + 1).map_or(rest(last).translation, |n| n.at);
            let parts = b.at.dot(b.rest * b.hinge.cross(next)) > 0.0;
            let (up, down) = (b.high[0], -b.low[0]);
            if up > 1.5 * down || (down <= 1.5 * up && !parts) {
                b.high[0]
            } else {
                b.low[0]
            }
        })
        .collect();
    // How far each bends to be straight, from the second on: a knee without a
    // limit does not go beyond that, or a leg that stood straight could bend it
    // backward.
    let straight: Vec<f32> = (0..bends.len())
        .map(|k| {
            if k == 0 {
                return 0.0;
            }
            let next = bends.get(k + 1).map_or(rest(last).translation, |n| n.at);
            let b = &bends[k];
            let above = b.rest.conjugate() * b.at;
            atan2(b.hinge.dot(next.cross(above)), next.dot(above))
        })
        .collect();
    for k in 1..bends.len() {
        if !limits.contains_key(&turning[k]) {
            let b = &mut bends[k];
            if fold[k] > 0.0 {
                b.low[0] = straight[k].clamp(b.low[0], 0.0);
            } else {
                b.high[0] = straight[k].clamp(0.0, b.high[0]);
            }
        }
    }
    // A leg folds each joint the way it folds farthest, by as much as it has
    // to shorten, and a little more in the air.
    let hip = base.transform_point(rest(turning[0]).translation);
    let short = 1.0 - goal.distance(hip) / l.sole.distance(l.rig.hip).max(1e-6);
    let deep = (2.2 * short.max(0.0) + 0.15 * folded).min(0.9);
    let on = if l.state.swing < 0.5 {
        1.0 - folded
    } else {
        0.0
    };
    let speed = gait.velocity.length();
    let long = (length * size).max(1e-6);
    let most = QUICK * (GRAVITY / long + speed * speed / (long * long)).sqrt() * w.step;
    for (k, (b, &n)) in bends.iter_mut().zip(turning).enumerate() {
        if k > 0 {
            b.ease = deep * fold[k];
        }
        match last_pose {
            // It bends on from where it was, or it would leap to another way
            // of standing on the same place; in the air at `QUICK` at most.
            Some(p) => {
                b.take(p[n as usize].rotation);
                // In the air none goes beyond straight, and one without a limit
                // stays short of it.
                let back = -fold[k].signum();
                let far = if limits.contains_key(&n) {
                    straight[k]
                } else {
                    back * (back * straight[k] - TAUT).max(-KNEE)
                };
                let swings = k > 0 && !l.state.planted && back * straight[k] >= 0.0 && far != 0.0;
                let straight = if swings { far } else { straight[k] };
                // One bent back beyond straight comes round again, or its leg
                // would have to stretch first to fold.
                if k > 0 && (b.bend - straight) * fold[k] < 0.0 {
                    b.stiff[0] *= BACK;
                } else {
                    b.ease = mix(b.ease, b.bend, 0.6 * on);
                }
                if !l.state.planted || foot.lands {
                    b.hold(most);
                }
                // As its leg lifts it folds, and hardly opens again.
                if k > 0 && lifts && fold[k] < 0.0 {
                    b.high[0] = b.high[0].min((b.bend + OPENS).max(b.low[0]));
                } else if k > 0 && lifts {
                    b.low[0] = b.low[0].max((b.bend - OPENS).min(b.high[0]));
                }
                if swings && fold[k] < 0.0 {
                    b.high[0] = b.high[0].min(straight.max(b.bend));
                } else if swings {
                    b.low[0] = b.low[0].max(straight.min(b.bend));
                }
            }
            None => b.turn(b.ease, 0.0),
        }
    }
    let mut toe = joint(last);
    toe.turn(folded * 0.45 * toe.high[0], 0.0);

    let normal = (turned.conjugate() * foot.normal).normalize_or(Vec3::Y);
    // A standing foot keeps the way it was put down as the body turns on; a
    // lifted one comes round.
    let kept = wrap_angle(l.state.heading - gait.heading)
        * if l.state.planted {
            1.0
        } else {
            1.0 - smoothstep01(l.state.swing)
        };
    let rest_turn = stance[last as usize].rotation;
    let paw = Paw {
        at: toe.at,
        rest: toe.rest,
        limit: limits.get(&last).copied(),
        sole: rest_turn.conjugate() * (l.sole - l.rig.ankle),
        lies: unit(rotation_arc(Vec3::Y, normal) * quat_from_axis_angle(Vec3::Y, kept) * rest_turn),
        hangs: toe.local,
        lifted: folded,
        was: last_pose
            .filter(|_| !l.state.planted || foot.lands)
            .map(|p| (p[last as usize].rotation, most, cos(0.5 * most))),
    };
    let beside = |at: Vec3, off: Vec3| match &way {
        Some(way) => {
            let along = inverse.transform_vector3(way.along).normalize_or_zero();
            let aside = BESIDE * off.with_y(0.0).cross(along).length();
            inverse.transform_point3(way.beside(frame.transform_point3(at), aside * size))
        }
        None => at,
    };
    let close = if l.state.planted { CLOSE } else { NEAR };
    // One that comes down stretches no farther than it stands, or it could
    // not give way as the body drops onto it.
    let ankle = l.rig.ankle - l.sole;
    let stretch = |long: f32| hip + (goal + ankle - hip).clamp_length_max(long) - ankle;
    if foot.lands {
        let short = goal - stretch(l.rig.whole + SLIPS * length);
        if short.length() > 0.004 * length {
            return short;
        }
    }
    let aim = if l.state.planted {
        goal
    } else if let (true, Some(p)) = (lifts, last_pose) {
        // A foot that lifts stands still at first while the body goes on: its
        // leg folds, and does not stretch out after it again.
        let mut at = base;
        for b in &bends {
            at = Trs::new(
                at.transform_point(b.at),
                unit(at.rotation * b.local),
                at.scale,
            );
        }
        let turned = unit(at.rotation * p[last as usize].rotation);
        let sole = at.transform_point(paw.at) + turned * (paw.sole * base.scale);
        hip + (goal - hip).clamp_length_max(sole.distance(hip))
    } else {
        stretch(l.rig.whole)
    };
    // Out of reach it lags behind: in the air on its way, rather than reaching
    // on beside it, and else over the ground, not in it.
    let lags = |near: Vec3| {
        let off = goal - near;
        if l.state.planted {
            return near + normal * off.dot(normal).max(0.0);
        }
        let way = beside(near, off);
        if lifts {
            return way;
        }
        // Coming down it hangs over its place as low as its leg reaches, the
        // more the steeper its leg stands, or a stair's edge on its way would
        // fold the leg just before it lands.
        let (away, long) = ((goal - hip).with_y(0.0), near.distance_squared(hip));
        let high = (long - away.length_squared()).max(0.0);
        let over = goal.with_y((hip.y - high.sqrt()).max(goal.y));
        way.lerp(over, high / long.max(1e-9))
    };
    let far = |a: Vec3, b: Vec3| a.distance(b) > 0.004 * length;
    let mut near = if far(goal, aim) { lags(aim) } else { aim };
    let mut left = bend(bench, &mut bends, base, &paw, near, length, close);
    if far(near - left, near) {
        near = lags(near - left);
        left = bend(bench, &mut bends, base, &paw, near, length, close);
    }
    // One that comes out below its way aims as much above it.
    if !l.state.planted && left.y > 0.001 * length {
        let above = near + Vec3::Y * (2.0 * left.y);
        left = near - above + bend(bench, &mut bends, base, &paw, above, length, close);
    }
    let off = goal - near + left;
    let mut above = base.rotation;
    let mut turns: Vec<Quat> = Vec::with_capacity(l.rig.chain.len());
    for b in &bends {
        turns.push(b.local);
        above = unit(above * b.local);
    }
    turns.push(paw.turn(above).0);
    for (&n, t) in l.rig.chain.iter().zip(turns) {
        w.pose.nodes[n as usize].rotation = t;
    }
    off
}
