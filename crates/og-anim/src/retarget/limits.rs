//! Bind-frame approximations, not medical limits. Reference ranges in degrees:
//! JOA/JARM, Range of Joint Motion (April 2022), II–V and appendix
//! https://jssf.jp/medical/download/parlance1_2.pdf (elbow 145, knee 130,
//! MCP/PIP/DIP 90/100/80, thumb MCP/IP 60/80, neck 50/60), and AAOS in
//! Norkin & White, Measurement of Joint Motion, 6e, table A.1 (shoulder
//! horizontal reach uses the JOA 135, rotation 90; wrist flexion 80,
//! forearm roll 80). A circular cone uses a single envelope for both axes.
//! The hand gets the forearm roll since the elbow is a pure hinge. A bend
//! already present in the bind pose counts towards the hinge's excursion.

use super::*;
use crate::JointLimit;
use og_core::math::atan2;
use std::collections::BTreeMap;

impl HumanoidMap {
    /// Node-indexed defaults shared by IK, move baking and inspection. Never
    /// apply these to a sampled clip. A partial rig gets only measurable axes.
    pub fn joint_limits(&self, rest: &[Trs]) -> BTreeMap<u32, JointLimit> {
        let mut limits = BTreeMap::new();
        let at = |b: usize| rest.get(self.nodes[b] as usize).map(|t| t.translation);
        let Some(forward) = [LEG, [ARM[0] + 1, ARM[1] + 1]]
            .into_iter()
            .find_map(|[l, r]| (at(l)? - at(r)?).cross(Vec3::Y).try_normalize())
        else {
            return limits;
        };
        if at(HIPS).is_none() {
            return limits;
        }
        let mut add = |b: usize, axis: Vec3, swing: f32, lo: f32, hi: f32| {
            let node = self.nodes[b];
            if let (Some(frame), Some(axis)) = (rest.get(node as usize), axis.try_normalize()) {
                limits.insert(
                    node,
                    JointLimit {
                        axis: frame.rotation.conjugate() * axis,
                        swing: swing.to_radians(),
                        twist_min: lo.to_radians(),
                        twist_max: hi.to_radians(),
                        ..Default::default()
                    },
                );
            }
        };
        add(NECK, Vec3::Y, 50., -60., 60.);
        add(HEAD, Vec3::Y, 50., -60., 60.);
        for side in 0..2 {
            let arm = ARM[side] + 1;
            let leg = LEG[side];
            for (root, bend, max) in [(arm, forward, 145.), (leg, -forward, 130.)] {
                let (Some(a), Some(b), Some(c)) = (at(root), at(root + 1), at(root + 2)) else {
                    continue;
                };
                let upper = (b - a).normalize_or_zero();
                let lower = (c - b).normalize_or_zero();
                let expected = upper.cross(bend).normalize_or_zero();
                let cross = upper.cross(lower);
                let axis = if cross.dot(expected).abs() > 0.02 {
                    cross.normalize() * cross.dot(expected).signum()
                } else {
                    expected
                };
                let flex = atan2(cross.dot(axis), upper.dot(lower)).to_degrees();
                add(root + 1, axis, 0., -flex, max - flex);
                if root == arm {
                    add(arm, upper, 135., -90., 90.);
                    add(arm + 2, lower, 80., -80., 80.);
                }
            }
            let base = FINGERS[side];
            let Some(palm) = self.palm(rest, arm + 2) else {
                continue;
            };
            for i in 0..15 {
                let b = base + i;
                let Some(p) = at(b) else { continue };
                let Some(direction) = (if i % 3 == 2 {
                    at(b - 1).map(|prev| p - prev)
                } else {
                    at(b + 1).map(|next| next - p)
                }) else {
                    continue;
                };
                let (spread, lo, hi) = match i {
                    0 => (60., -10., 60.),
                    1 => (0., -10., 60.),
                    2 => (0., -10., 80.),
                    _ if i % 3 == 0 => (20., -45., 90.),
                    _ if i % 3 == 1 => (0., 0., 100.),
                    _ => (0., 0., 80.),
                };
                add(b, direction.cross(palm), spread, lo, hi);
            }
        }
        limits
    }
}
