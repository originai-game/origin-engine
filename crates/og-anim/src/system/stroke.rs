//! `og.Stroke`: a chain of bones beats as its entity moves. The game moves
//! the entity; this reads how fast it goes and turns, beats as often as a
//! tail or a wing sweeping that far has to at that speed, and turns each
//! joint (within its og.JointLimit) from the pose it finds. It keeps no
//! ground, so whatever swims or flies, any way up, is the same to it.

use super::constraints::{Limits, resolve_bone};
use super::gait::settles;
use super::*;
use og_core::math::{atan2, quat_from_axis_angle, sin_cos};
use std::f32::consts::TAU;

/// The speed a chain swings in full from, in its own lengths a second, where
/// og.Stroke.cruise names none: a trout's tail beat stops growing at one to
/// two (Bainbridge 1958).
const CRUISE: f32 = 1.5;
/// The least effort beats are counted for: at rest a chain that keeps still
/// would have to beat without end.
const LEAST: f32 = 0.05;

/// A chain at rest.
pub(super) struct Chain {
    nodes: Vec<u32>,
    /// Where its joints are in model space, then its end.
    at: Vec<Vec3>,
    /// How the parent of each is turned there.
    above: Vec<Quat>,
}

/// The skin, joint, bone, count and end an og.Stroke names.
type ChainKey = (u32, u32, Str64, u32, [u32; 3]);

/// The chains found on a skeleton so far.
#[derive(Default)]
pub(super) struct Chains(Vec<(ChainKey, Arc<Chain>)>);

impl Chains {
    /// The chain `stroke` names on `w`, which has this skeleton.
    pub(super) fn find(&mut self, w: &Work, stroke: &Stroke) -> Result<Arc<Chain>> {
        let tail = stroke.tail_offset;
        let key = (
            w.skeleton.skin,
            stroke.joint,
            stroke.bone,
            stroke.bones,
            tail.to_array().map(f32::to_bits),
        );
        if let Some((_, chain)) = self.0.iter().find(|(k, _)| *k == key) {
            return Ok(chain.clone());
        }
        let last = resolve_bone(w, &stroke.bone, stroke.joint, "og.Stroke.joint")?;
        let nodes = ik::chain(&w.asset, last, stroke.bones.max(1) - 1).ok_or_else(|| {
            invalid(format!(
                "og.Stroke: fewer than {} bones down to '{}'",
                stroke.bones, w.asset.nodes[last as usize].name
            ))
        })?;
        let local = w.asset.rest_pose();
        let rest = w.asset.model_space(&local);
        let tail = if tail == Vec3::ZERO {
            tail_of(&w.asset, &local, &nodes, nodes.len() - 1)
        } else {
            tail
        };
        let at = nodes.iter().map(|&n| rest[n as usize].translation);
        let end = rest[last as usize].transform_point(tail);
        let above = nodes.iter().map(|&n| {
            let parent = w.asset.nodes[n as usize].parent;
            rest.get(parent as usize)
                .map_or(Quat::IDENTITY, |p| p.rotation)
        });
        let chain = Arc::new(Chain {
            at: at.chain([end]).collect(),
            above: above.collect(),
            nodes,
        });
        self.0.push((key, chain.clone()));
        Ok(chain)
    }
}

/// One bone's share of a beat: how much of the swing it takes, times the
/// cosine and the sine of how much later than the first it takes it.
type Share = (f32, f32);

impl Chain {
    /// Every bone's share of `s`'s beat.
    fn shares(&self, s: &Stroke) -> impl Iterator<Item = Share> + use<> {
        let last = (self.nodes.len() - 1) as f32;
        let (root, waves) = (s.root, s.waves);
        (0..self.nodes.len()).map(move |i| {
            let t = i as f32 / last.max(1.0);
            let share = if last > 0.0 {
                root + (1.0 - root) * t
            } else {
                1.0
            };
            if waves == 0.0 {
                return (share, 0.0);
            }
            let (late, now) = sin_cos(TAU * waves * t);
            (share * now, share * late)
        })
    }

    /// Its length across `axis`, and how far its end goes to either side for
    /// a small swing of one radian.
    fn sweep(&self, shares: &[Share], axis: Vec3) -> (f32, f32) {
        let (mut length, mut now, mut late) = (0.0, 0.0, 0.0);
        for (ends, share) in self.at.windows(2).zip(shares) {
            let bone = (ends[1] - ends[0]).reject_from_normalized(axis).length();
            length += bone;
            now += bone * share.0;
            late += bone * share.1;
        }
        (length, (now * now + late * late).sqrt())
    }
}

/// Advances `s` by how `w` moved since it was last posed, or by the beat of
/// `leader` if it has one, and turns `w`'s `chain` as far as that asks.
pub(super) fn step(
    w: &mut Work,
    chain: &Chain,
    s: &mut Stroke,
    leader: Option<&Stroke>,
    limits: &Limits,
) {
    let shares: Vec<Share> = chain.shares(s).collect();
    let (scale, facing, place) = w.world_matrix().to_scale_rotation_translation();
    let size = scale.y.abs().max(1e-6);
    let (length, sweep) = chain.sweep(&shares, s.axis.normalize_or(Vec3::Y));
    beat(
        s,
        w.step,
        (facing, place),
        (length * size, sweep * size),
        leader,
    );
    swing(w, chain, s, &shares, size, limits);
}

/// Advances `s` by `dt` to where its entity is now, for a chain `length` long
/// whose end goes `sweep` to either side for each radian of a small swing.
fn beat(
    s: &mut Stroke,
    dt: f32,
    (facing, place): (Quat, Vec3),
    (length, sweep): (f32, f32),
    leader: Option<&Stroke>,
) {
    let axis = s.axis.normalize_or(Vec3::Y);
    let moved = place - s.place;
    let placed = s.teleport_distance > 0.0 && moved.length() > s.teleport_distance;
    if !s.started || placed {
        s.started = true;
        (s.velocity, s.turn) = (s.flow, 0.0);
        s.speed = 0.0;
    } else if dt > 0.0 {
        let k = settles(dt);
        let was = (s.velocity - s.flow).length();
        s.velocity += (moved / dt - s.velocity) * k;
        let speed = (s.velocity - s.flow).length();
        let mut by = facing * s.last_quaternion.conjugate();
        if by.w < 0.0 {
            by = -by;
        }
        let v = Vec3::new(by.x, by.y, by.z);
        let angle = 2.0 * atan2(v.length(), by.w);
        let turned = v.normalize_or_zero().dot(facing * axis) * angle;
        s.turn += (turned / dt - s.turn) * k;
        // Turning on the spot sweeps its end round too.
        let round = 0.5 * s.turn.abs() * length;
        let wants = speed + s.surge * (speed - was) / dt + round;
        s.speed += (wants.max(0.0) - s.speed) * k;
    }
    (s.place, s.last_quaternion) = (place, facing);

    if let Some(leader) = leader {
        (s.rate, s.effort) = (leader.rate, leader.effort);
        s.phase = (leader.phase - s.lag).rem_euclid(1.0);
        return;
    }
    let cruise = if s.cruise > 0.0 {
        s.cruise
    } else {
        (CRUISE * length).max(1e-6)
    };
    s.effort = s.quiet + (1.0 - s.quiet) * (s.speed / cruise).min(1.0);
    let wide = 2.0 * s.swing * s.effort.max(LEAST) * sweep;
    let follows = if wide > 1e-6 {
        s.strouhal * s.speed / wide
    } else {
        0.0
    };
    let rate = (s.idle * s.idle + follows * follows).sqrt();
    s.rate = if s.most > 0.0 { rate.min(s.most) } else { rate };
    s.phase = (s.phase + s.rate * dt).rem_euclid(1.0);
}

/// Turns the joints of `w`'s `chain` as far as `s` has them now.
fn swing(w: &mut Work, chain: &Chain, s: &Stroke, shares: &[Share], size: f32, limits: &Limits) {
    let limits = limits.get(&w.entity.to_bits());
    let axis = s.axis.normalize_or(Vec3::Y);
    // A point so far ahead on the curve it goes along faces that much farther
    // round. At rest that has no end, so it closes on the most it may.
    let first = chain.at[0].z;
    let reach = chain.at[chain.nodes.len()].z - first;
    let round = s.turn * reach * size;
    let speed = (s.velocity - s.flow).length();
    let tight = s.steer * speed + round.abs();
    let curve = if tight > 0.0 {
        s.steer * round / tight
    } else {
        0.0
    };
    let (up, along) = sin_cos(TAU * s.phase);
    let back = 0.5 - 0.5 * along;
    let held = s.bend + s.fold * back * back;
    let count = chain.nodes.len() as f32;
    let mut turned = 0.0;
    for (i, (&node, share)) in chain.nodes.iter().zip(shares).enumerate() {
        let mut angle = s.swing * s.effort * (up * share.0 - along * share.1);
        angle += held * (i + 1) as f32 / count;
        if curve != 0.0 {
            let middle = 0.5 * (chain.at[i].z + chain.at[i + 1].z);
            angle += curve * (middle - first) / reach;
        }
        angle *= s.weight;
        let by = quat_from_axis_angle(chain.above[i].conjugate() * axis, angle - turned);
        turned = angle;
        let local = unit(by * w.pose.nodes[node as usize].rotation);
        let limit = limits.and_then(|l| l.get(&node));
        w.pose.nodes[node as usize].rotation = limit.map_or(local, |l| {
            l.clamp(w.asset.nodes[node as usize].rest.rotation, local)
        });
    }
}
