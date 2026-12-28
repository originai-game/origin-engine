//! A move's track: what a held weapon and the body under it do at each
//! 60 Hz tick of a clip, and the facts read off it. The cook writes it for
//! an authored move and `og inspect move` measures any clip with it, so
//! both give the same numbers.
//!
//! Positions are in model space, in the skeleton's units, as the clip
//! poses them: the root's travel is in them. [`MoveTick::root`] is that
//! travel, so `p - root` on x and z is where `p` is with
//! `Skeleton.rootMotion: "off"`, which pins it.
//!
//! Facts only. Nothing here says whether a move is good.

use crate::asset::{ClipAsset, NONE, SkeletonAsset, bind};
use crate::pose::{Pose, sample};
use crate::retarget::{HumanoidMap, PLANT_HEIGHT};
use crate::xform::Trs;
use og_core::glam::{Quat, Vec3};
use og_core::math::acos;

/// Ticks per second a move is tracked at: the simulation's.
pub const MOVE_RATE: f32 = 60.0;

/// The tip counts as still below this part of its peak speed.
pub const STILL_PART: f32 = 0.01;

const DEGREES: f32 = 57.295_78;

/// What to follow through a clip. A node that is not there is [`NONE`].
#[derive(Clone, Debug, PartialEq)]
pub struct MoveProbe {
    /// The node the weapon hangs from; the points below are in its frame.
    pub hand: u32,
    /// Where the blade starts and ends.
    pub blade: [Vec3; 2],
    /// The way the cutting edge faces, across the blade.
    pub edge: Vec3,
    /// The other hand's node and where on the weapon it holds.
    pub off_hand: Option<(u32, Vec3)>,
    /// The left and right foot.
    pub feet: [u32; 2],
    /// Each side's upper arm, lower arm, hand and the middle finger's
    /// first joint (the hand's own line; [`NONE`] measures the wrist from
    /// its rest instead).
    pub arms: [[u32; 4]; 2],
    /// The node whose translation is the move's travel.
    pub root: u32,
}

impl MoveProbe {
    /// The feet and arms of a humanoid map, the weapon on `hand`, the
    /// travel on `root`.
    pub fn humanoid(map: &HumanoidMap, hand: u32, root: u32) -> MoveProbe {
        let node = |bone: &str| map.node(bone).unwrap_or(NONE);
        MoveProbe {
            hand,
            blade: [Vec3::ZERO, Vec3::Y],
            edge: Vec3::Z,
            off_hand: None,
            feet: [node("leftFoot"), node("rightFoot")],
            arms: ["left", "right"].map(|side| {
                ["UpperArm", "LowerArm", "Hand", "MiddleProximal"]
                    .map(|bone| node(&format!("{side}{bone}")))
            }),
            root,
        }
    }
}

/// One tick of a move.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoveTick {
    /// Where the weapon's node is and how it is turned: what hangs from
    /// that node, an effect as much as the weapon, stands so.
    pub hand: Vec3,
    pub hand_rotation: Quat,
    pub blade_root: Vec3,
    pub blade_tip: Vec3,
    /// Unit, the way the edge faces.
    pub edge: Vec3,
    /// How far the other hand is from where it holds the weapon.
    pub off_hand: f32,
    pub feet: [Vec3; 2],
    /// Whether each foot is within [`PLANT_HEIGHT`] of its lowest.
    pub planted: [bool; 2],
    /// The root's travel from its rest place.
    pub root: Vec3,
    /// The tip's speed over the tick before, per second.
    pub tip_speed: f32,
    /// The part of `tip_speed` along the blade, point first positive.
    pub thrust: f32,
    /// Degrees the blade turned over the tick before.
    pub turn: f32,
    /// Degrees between the edge and the way the tip goes: 0 edge first,
    /// 180 back first, 90 flat. 0 while the tip is still.
    pub edge_off: f32,
    /// Degrees between each lower arm and its hand's line to the middle
    /// finger; without that finger, degrees the hand swings from its rest.
    /// A twist about the arm is in neither.
    pub wrist: [f32; 2],
    /// Each elbow's bend plane normal, zero while the arm is straight.
    elbow: [Vec3; 2],
}

/// A clip tracked tick by tick: `ticks + 1` entries, the first at time 0.
#[derive(Clone, Debug, PartialEq)]
pub struct MoveTrack {
    pub ticks: Vec<MoveTick>,
}

/// One foot over a move.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FootFacts {
    /// Ticks it is planted.
    pub planted: u32,
    /// The farthest it drifts along the ground while planted, from where
    /// each plant began: as the clip travels, and with the root pinned.
    pub slip: f32,
    pub slip_in_place: f32,
    pub slip_tick: u32,
    pub slip_in_place_tick: u32,
}

/// One arm over a move.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArmFacts {
    /// Times the elbow's bend flips to the other side between two ticks.
    pub elbow_flips: u32,
    /// The largest [`MoveTick::wrist`].
    pub wrist_peak: f32,
    pub wrist_peak_tick: u32,
}

/// What a track shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MoveFacts {
    /// The last tick's index.
    pub ticks: u32,
    pub tip_speed_peak: f32,
    pub tip_speed_peak_tick: u32,
    pub turn_peak: f32,
    pub turn_peak_tick: u32,
    /// The largest change of `turn` between two neighbouring ticks.
    pub turn_change: f32,
    pub turn_change_tick: u32,
    /// The run of ticks around the speed peak with the tip above half of
    /// it, first and last. None when the tip never moves.
    pub window: Option<[u32; 2]>,
    /// The mean of `edge_off` over the window.
    pub window_edge_off: f32,
    /// The fastest the tip goes point first, and the run of ticks around
    /// it above half of that. None when it never does.
    pub thrust_peak: f32,
    pub thrust_peak_tick: u32,
    pub thrust_window: Option<[u32; 2]>,
    /// Runs of ticks with the tip still, between its first and last
    /// moving tick.
    pub still: Vec<[u32; 2]>,
    pub off_hand_peak: f32,
    pub off_hand_peak_tick: u32,
    pub feet: [FootFacts; 2],
    pub arms: [ArmFacts; 2],
    /// The root's farthest travel along the ground, and where it ends.
    pub root_peak: f32,
    pub root_net: f32,
    /// Whether the blade and the root end where they began (to 0.1 mm).
    pub loops: bool,
}

/// Tracks `clip` on `skeleton`.
pub fn track_move(skeleton: &SkeletonAsset, clip: &ClipAsset, probe: &MoveProbe) -> MoveTrack {
    track_move_with_pose(skeleton, clip, probe, |_, _| {})
}

/// As [`track_move`], also visiting each sampled pose and its model-space
/// transforms in tick order, for measurements that need the whole skin.
pub fn track_move_with_pose(
    skeleton: &SkeletonAsset,
    clip: &ClipAsset,
    probe: &MoveProbe,
    mut visit: impl FnMut(&Pose, &[Trs]),
) -> MoveTrack {
    let binding = bind(skeleton, clip);
    let rest_local = skeleton.rest_pose();
    let rest = skeleton.model_space(&rest_local);
    let at = |m: &[Trs], n: u32| (n != NONE).then(|| m[n as usize]);
    let count = (f64::from(clip.duration) * f64::from(MOVE_RATE)).round() as u32;
    let mut pose = Pose::rest(skeleton);
    let mut ticks: Vec<MoveTick> = Vec::with_capacity(count as usize + 1);
    for k in 0..=count {
        let t = (k as f32 / MOVE_RATE).min(clip.duration);
        pose.nodes.copy_from_slice(&rest_local);
        sample(skeleton, clip, &binding, t, NONE, &mut pose);
        let m = skeleton.model_space(&pose.nodes);
        visit(&pose, &m);
        let mut tick = MoveTick::default();
        if let Some(hand) = at(&m, probe.hand) {
            tick.hand = hand.translation;
            tick.hand_rotation = hand.rotation;
            tick.blade_root = hand.transform_point(probe.blade[0]);
            tick.blade_tip = hand.transform_point(probe.blade[1]);
            tick.edge = (hand.rotation * probe.edge).normalize_or_zero();
            if let Some((node, grip)) = probe.off_hand
                && let Some(off) = at(&m, node)
            {
                tick.off_hand = off.translation.distance(hand.transform_point(grip));
            }
        }
        for side in 0..2 {
            if let Some(foot) = at(&m, probe.feet[side]) {
                tick.feet[side] = foot.translation;
            }
            let [upper, lower, hand, finger] = probe.arms[side];
            if let (Some(a), Some(b), Some(c)) = (at(&m, upper), at(&m, lower), at(&m, hand)) {
                let n = (b.translation - a.translation).cross(c.translation - b.translation);
                // A straight arm has no side to flip from.
                let straight = 1e-3
                    * (b.translation - a.translation).length()
                    * (c.translation - b.translation).length();
                tick.elbow[side] = if n.length() > straight { n } else { Vec3::ZERO };
                tick.wrist[side] = if let Some(f) = at(&m, finger) {
                    angle(c.translation - b.translation, f.translation - c.translation)
                } else {
                    // The turn from rest in the lower arm's frame, less
                    // its twist about the arm.
                    let along = rest_local[hand as usize].translation;
                    let turned = pose.nodes[hand as usize].rotation
                        * rest_local[hand as usize].rotation.conjugate();
                    angle(turned * along, along)
                };
            }
        }
        if let (Some(root), Some(r0)) = (at(&m, probe.root), at(&rest, probe.root)) {
            tick.root = root.translation - r0.translation;
        }
        if let Some(prev) = ticks.last() {
            let step = tick.blade_tip - prev.blade_tip;
            tick.tip_speed = step.length() * MOVE_RATE;
            let (now, before) = (
                tick.blade_tip - tick.blade_root,
                prev.blade_tip - prev.blade_root,
            );
            // Along the blade as it lay midway, so a pure turn has none.
            let along = (now.normalize_or_zero() + before.normalize_or_zero()).normalize_or_zero();
            tick.thrust = step.dot(along) * MOVE_RATE;
            tick.turn = angle(now, before);
            tick.edge_off = angle(tick.edge, step);
        }
        ticks.push(tick);
    }
    for side in 0..2 {
        let lowest = ticks
            .iter()
            .map(|t| t.feet[side].y)
            .fold(f32::INFINITY, f32::min);
        for t in &mut ticks {
            t.planted[side] = probe.feet[side] != NONE && t.feet[side].y - lowest <= PLANT_HEIGHT;
        }
    }
    MoveTrack { ticks }
}

/// Degrees between two directions; 0 when either has no length.
fn angle(a: Vec3, b: Vec3) -> f32 {
    let l = a.length() * b.length();
    if l > 0.0 {
        acos((a.dot(b) / l).clamp(-1.0, 1.0)) * DEGREES
    } else {
        0.0
    }
}

impl MoveTrack {
    pub fn facts(&self) -> MoveFacts {
        let t = &self.ticks;
        let mut f = MoveFacts {
            ticks: t.len().saturating_sub(1) as u32,
            ..Default::default()
        };
        let Some((first, last)) = t.first().zip(t.last()) else {
            return f;
        };
        for (i, tick) in t.iter().enumerate() {
            let i = i as u32;
            if tick.tip_speed > f.tip_speed_peak {
                (f.tip_speed_peak, f.tip_speed_peak_tick) = (tick.tip_speed, i);
            }
            if tick.thrust > f.thrust_peak {
                (f.thrust_peak, f.thrust_peak_tick) = (tick.thrust, i);
            }
            if tick.turn > f.turn_peak {
                (f.turn_peak, f.turn_peak_tick) = (tick.turn, i);
            }
            if tick.off_hand > f.off_hand_peak {
                (f.off_hand_peak, f.off_hand_peak_tick) = (tick.off_hand, i);
            }
            if i > 0 {
                let change = (tick.turn - t[i as usize - 1].turn).abs();
                if change > f.turn_change {
                    (f.turn_change, f.turn_change_tick) = (change, i);
                }
            }
            f.root_peak = f.root_peak.max(tick.root.with_y(0.0).length());
        }
        f.root_net = last.root.with_y(0.0).length();
        f.loops = last.blade_tip.distance(first.blade_tip) < 1e-4
            && last.blade_root.distance(first.blade_root) < 1e-4
            && last.root.distance(first.root) < 1e-4;
        // The run of ticks around `peak` whose value is above half of its.
        let run = |peak: u32, value: &dyn Fn(&MoveTick) -> f32| {
            let fast = |i: usize| value(&t[i]) > 0.5 * value(&t[peak as usize]);
            let (mut a, mut b) = (peak as usize, peak as usize);
            while a > 1 && fast(a - 1) {
                a -= 1;
            }
            while b + 1 < t.len() && fast(b + 1) {
                b += 1;
            }
            [a, b]
        };
        if f.thrust_peak > 0.0 {
            f.thrust_window = Some(run(f.thrust_peak_tick, &|k| k.thrust).map(|i| i as u32));
        }
        if f.tip_speed_peak > 0.0 {
            let peak = f.tip_speed_peak_tick as usize;
            let [a, b] = run(f.tip_speed_peak_tick, &|k| k.tip_speed);
            f.window = Some([a as u32, b as u32]);
            f.window_edge_off =
                t[a..=b].iter().map(|k| k.edge_off).sum::<f32>() / (b - a + 1) as f32;
            let moving = |i: usize| t[i].tip_speed > STILL_PART * f.tip_speed_peak;
            let (from, to) = (
                (1..t.len()).find(|&i| moving(i)).unwrap_or(peak),
                (1..t.len()).rfind(|&i| moving(i)).unwrap_or(peak),
            );
            let mut i = from;
            while i <= to {
                if moving(i) {
                    i += 1;
                    continue;
                }
                let start = i;
                while i <= to && !moving(i) {
                    i += 1;
                }
                f.still.push([start as u32, i as u32 - 1]);
            }
        }
        for side in 0..2 {
            let foot = &mut f.feet[side];
            // Where the running plant began, as the clip travels and pinned.
            let mut plant: Option<[Vec3; 2]> = None;
            for (i, tick) in t.iter().enumerate() {
                if !tick.planted[side] {
                    plant = None;
                    continue;
                }
                foot.planted += 1;
                let here = [tick.feet[side], tick.feet[side] - tick.root].map(|p| p.with_y(0.0));
                let from = *plant.get_or_insert(here);
                let slip = here[0].distance(from[0]);
                let pinned = here[1].distance(from[1]);
                if slip > foot.slip || foot.planted == 1 {
                    (foot.slip, foot.slip_tick) = (slip, i as u32);
                }
                if pinned > foot.slip_in_place || foot.planted == 1 {
                    (foot.slip_in_place, foot.slip_in_place_tick) = (pinned, i as u32);
                }
            }
            let arm = &mut f.arms[side];
            let mut bent = Vec3::ZERO;
            for (i, tick) in t.iter().enumerate() {
                if tick.wrist[side] > arm.wrist_peak {
                    (arm.wrist_peak, arm.wrist_peak_tick) = (tick.wrist[side], i as u32);
                }
                let n = tick.elbow[side];
                if n == Vec3::ZERO {
                    continue;
                }
                if n.dot(bent) < 0.0 {
                    arm.elbow_flips += 1;
                }
                bent = n;
            }
        }
        f
    }
}
