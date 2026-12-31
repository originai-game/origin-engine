//! The lock of a walker's own feet. It keeps a planted shoe where it landed
//! while clips blend, and changes the pose no more than that needs.

use super::constraints::PreparedFootLock;
use super::*;

/// The most a shoe is moved from where the clips put it, metres: past it the
/// shoe slides, because a leg bent to hold it looks worse.
const SLACK: f32 = 0.08;
/// The share of its length a corrected leg reaches where the clip's is
/// shorter: past it a centimetre more turns the knee by tens of degrees.
const REACH: f32 = 0.985;

pub(super) fn prepare(
    sh: &Shared,
    w: &Work,
    key: u64,
    mut fl: FootLock,
    prev: LockState,
    foot: u32,
    leg: [u32; 3],
    scratch: &mut AnimScratch,
) -> PreparedFootLock {
    let (mut on, mut total, mut offsets) = ([0f32; 2], 0f32, [Vec3::ZERO; 2]);
    for &(clip, t, weight) in w.stance.iter().filter(|s| s.2 > 0.) {
        let (Some(p), Some(c)) =
            (sh.plants(w.skeleton.asset, clip, foot), sh.clips.get(&clip.0))
        else {
            continue;
        };
        total += weight;
        for (i, low) in p.contacts_at(c, t).into_iter().enumerate() {
            on[i] += if low { weight } else { 0. };
            offsets[i] += p.offsets[i] * weight;
        }
    }
    let frame = w.world_matrix();
    scratch.begin_skeleton(w.entity.to_bits(), w.asset.nodes.len());
    scratch.chain_model(&w.asset, &w.pose.nodes, &[foot, leg[0]]);
    let (shoe, hip) = (scratch.model[foot as usize], scratch.model[leg[0] as usize].translation);
    let local = offsets.map(|v| v / total.max(1e-6));
    let points = local.map(|v| frame.transform_point3(shoe.translation + shoe.rotation * v));

    // The ball carries the shoe from the heel's landing to toe-off.
    let down = [1, 0].into_iter().find(|&i| total > 0. && on[i] >= 0.5 * total);
    let left = match prev.lock {
        Lock::Held(at, i) => (at - points[i]).with_y(0.),
        Lock::Releasing(delta, _) => delta,
        _ => Vec3::ZERO,
    }
    .clamp_length_max(SLACK);
    let (lock, delta) = match (down, prev.lock) {
        (Some(i), _) => (Lock::Held(points[i] + left, i), left),
        (None, Lock::Held(..)) => (Lock::Releasing(left, 0.), left),
        (None, Lock::Releasing(_, t)) if t + w.step < fl.release => {
            let delta = left * (1. - w.step / (fl.release - t));
            (Lock::Releasing(delta, t + w.step), delta)
        }
        _ => (Lock::Free, Vec3::ZERO),
    };

    let length: f32 = [leg[1], leg[2]]
        .map(|n| (w.asset.nodes[n as usize].rest.translation).length())
        .iter()
        .sum();
    let (out, clip) = (
        shoe.translation + frame.inverse().transform_vector3(delta) - hip,
        (shoe.translation - hip).length(),
    );
    let ankle = hip + out.clamp_length_max(clip.max(REACH * length));
    fl.planted = down.is_some();
    fl.locked = matches!(lock, Lock::Held(..));
    PreparedFootLock {
        key,
        fl,
        foot,
        leg,
        state: LockState {
            skeleton: fl.skeleton,
            lock,
            sample: Some((foot, points)),
            ..LockState::default()
        },
        target: (delta != Vec3::ZERO).then(|| frame.transform_point3(ankle)),
        foot_rot: shoe.rotation,
        toe: None,
        local_sole: (shoe.scale.abs().min_element() > 1e-8).then(|| local.map(|v| v / shoe.scale)),
        pelvis: NONE,
        pelvis_drop: 0.,
    }
}
