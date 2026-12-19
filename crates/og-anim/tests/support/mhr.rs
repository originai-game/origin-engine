//! A synthetic skeleton under the 127 joint names of Meta's Momentum Human
//! Rig (MHR v1.2.2): its hierarchy, with simple proportions of its own
//! (metres, Y up, facing +Z, `l_` on +X). Like MHR, every joint's local +X
//! runs along its bone, `l_foot` and `l_talocrural` share the lower leg's
//! frame at the ankle, and the `*_twist*_proc` joints sit along their
//! limb in its frame. No MHR data is copied.

use og_anim::*;
use og_bundle::format::{NodeConstraintRow, node_constraint::TWIST};
use og_core::glam::{Quat, Vec3};
use og_core::math::quat_from_axis_angle;
use std::f32::consts::{FRAC_PI_2, PI};

pub fn mhr() -> SkeletonAsset {
    let up = quat_from_axis_angle(Vec3::Z, FRAC_PI_2);
    let down = quat_from_axis_angle(Vec3::Z, -FRAC_PI_2);
    let fwd = quat_from_axis_angle(Vec3::Y, -FRAC_PI_2);
    // (name, parent, model position, model frame)
    let mut joints: Vec<(String, String, Vec3, Quat)> = Vec::new();
    let mut add = |name: &str, parent: &str, p: [f32; 3], frame: Quat| {
        joints.push((name.into(), parent.into(), Vec3::from(p), frame));
    };
    add("body_world", "", [0., 0., 0.], Quat::IDENTITY);
    add("root", "body_world", [0., 0.92, 0.], Quat::IDENTITY);
    for (s, x) in [("l", 1.0f32), ("r", -1.0)] {
        let n = |name: &str| format!("{s}_{name}");
        let (hip, knee, ankle) = (
            [0.09 * x, 0.9, 0.],
            [0.09 * x, 0.48, 0.],
            [0.09 * x, 0.07, 0.],
        );
        add(&n("upleg"), "root", hip, down);
        add(&n("lowleg"), &n("upleg"), knee, down);
        add(&n("foot"), &n("lowleg"), ankle, down);
        add(&n("talocrural"), &n("foot"), ankle, down);
        add(
            &n("subtalar"),
            &n("talocrural"),
            [0.09 * x, 0.05, -0.03],
            fwd,
        );
        add(
            &n("transversetarsal"),
            &n("subtalar"),
            [0.09 * x, 0.04, 0.04],
            fwd,
        );
        add(
            &n("ball"),
            &n("transversetarsal"),
            [0.09 * x, 0.02, 0.12],
            fwd,
        );
        let along =
            |a: [f32; 3], b: [f32; 3], t: f32| Vec3::from(a).lerp(Vec3::from(b), t).to_array();
        for k in 1..=4 {
            add(
                &n(&format!("lowleg_twist{k}_proc")),
                &n("lowleg"),
                along(knee, ankle, k as f32 / 5.),
                down,
            );
        }
        for k in 0..=4 {
            add(
                &n(&format!("upleg_twist{k}_proc")),
                &n("upleg"),
                along(hip, knee, k as f32 / 4.),
                down,
            );
        }
    }
    add("c_spine0", "root", [0., 0.95, -0.02], up);
    add("c_spine1", "c_spine0", [0., 1.06, -0.02], up);
    add("c_spine2", "c_spine1", [0., 1.17, -0.02], up);
    add("c_spine3", "c_spine2", [0., 1.35, 0.], up);
    for (s, x) in [("r", -1.0f32), ("l", 1.0)] {
        let n = |name: &str| format!("{s}_{name}");
        let arm = if x > 0.0 {
            Quat::IDENTITY
        } else {
            quat_from_axis_angle(Vec3::Y, PI)
        };
        let (shoulder, elbow, wrist) = (
            [0.18 * x, 1.44, 0.],
            [0.45 * x, 1.44, 0.],
            [0.71 * x, 1.44, 0.],
        );
        add(&n("clavicle"), "c_spine3", [0.03 * x, 1.44, 0.03], arm);
        add(&n("uparm"), &n("clavicle"), shoulder, arm);
        add(&n("lowarm"), &n("uparm"), elbow, arm);
        add(&n("wrist_twist"), &n("lowarm"), wrist, arm);
        add(&n("wrist"), &n("wrist_twist"), wrist, arm);
        let fingers: [(&str, u32, f32, [f32; 5]); 5] = [
            ("pinky", 0, -0.03, [0.735, 0.78, 0.81, 0.83, 0.85]),
            ("ring", 1, -0.015, [0.795, 0.835, 0.86, 0.88, 0.0]),
            ("middle", 1, 0.005, [0.805, 0.85, 0.877, 0.9, 0.0]),
            ("index", 1, 0.025, [0.8, 0.84, 0.865, 0.885, 0.0]),
            ("thumb", 0, 0.045, [0.725, 0.745, 0.775, 0.805, 0.83]),
        ];
        for (finger, first, z, xs) in fingers {
            let count = if first == 0 { 4 } else { 3 };
            let mut parent = n("wrist");
            for k in 0..=count {
                let name = if k == count {
                    n(&format!("{finger}_null"))
                } else {
                    n(&format!("{finger}{}", first + k))
                };
                add(&name, &parent, [xs[k as usize] * x, 1.43, z], arm);
                parent = name;
            }
        }
        let along =
            |a: [f32; 3], b: [f32; 3], t: f32| Vec3::from(a).lerp(Vec3::from(b), t).to_array();
        for k in 1..=4 {
            add(
                &n(&format!("lowarm_twist{k}_proc")),
                &n("lowarm"),
                along(elbow, wrist, k as f32 / 5.),
                arm,
            );
        }
        for k in 0..=4 {
            add(
                &n(&format!("uparm_twist{k}_proc")),
                &n("uparm"),
                along(shoulder, elbow, k as f32 / 4.),
                arm,
            );
        }
    }
    add("c_neck", "c_spine3", [0., 1.48, 0.], up);
    add("c_neck_twist1_proc", "c_neck", [0., 1.53, 0.], up);
    add("c_neck_twist0_proc", "c_neck", [0., 1.48, 0.], up);
    add("c_head", "c_neck", [0., 1.58, 0.], up);
    add("c_jaw", "c_head", [0., 1.6, 0.04], fwd);
    add("c_teeth", "c_jaw", [0., 1.59, 0.09], fwd);
    add("c_jaw_null", "c_jaw", [0., 1.56, 0.12], fwd);
    let mut parent = "c_jaw".to_string();
    for k in 0..5 {
        let name = format!("c_tongue{k}");
        add(&name, &parent, [0., 1.585, 0.05 + 0.012 * k as f32], fwd);
        parent = name;
    }
    for (s, x) in [("r", -1.0f32), ("l", 1.0)] {
        add(&format!("{s}_eye"), "c_head", [0.032 * x, 1.66, 0.08], fwd);
        add(
            &format!("{s}_eye_null"),
            &format!("{s}_eye"),
            [0.032 * x, 1.66, 0.097],
            fwd,
        );
    }
    add("c_head_null", "c_head", [0., 1.8, 0.], up);

    let index = |name: &str| joints.iter().position(|j| j.0 == name);
    let nodes = joints
        .iter()
        .map(|(name, parent, p, frame)| {
            let (parent, pp, pf) = match index(parent) {
                Some(i) => (i as u32, joints[i].2, joints[i].3),
                None => (NONE, Vec3::ZERO, Quat::IDENTITY),
            };
            SkeletonNode {
                name: name.clone(),
                parent,
                rest: Trs::new(
                    pf.conjugate() * (*p - pp),
                    pf.conjugate() * *frame,
                    Vec3::ONE,
                ),
                mesh: NONE,
            }
        })
        .collect();
    let mut s = SkeletonAsset {
        nodes,
        ..Default::default()
    };
    let model = s.model_matrices(&s.rest_pose());
    let joints: Vec<u32> = (0..s.nodes.len() as u32).collect();
    let inverse_bind = joints
        .iter()
        .map(|&j| model[j as usize].inverse())
        .collect();
    s.skins.push(Skin {
        name: "mhr".into(),
        joints,
        inverse_bind,
    });
    s
}

/// MHR's twist joints as its parameter transform drives them, as `ogTwist`
/// drivers: each lower arm's and lower leg's a fifth more of the hand's or
/// foot's twist (a sibling's below the limb); each upper arm's, upper leg's
/// and the neck's undoing a share of its own bone's twist.
pub fn mhr_twists(s: &mut SkeletonAsset) {
    let mut drive = |node: String, source: String, weight: f32| {
        let (node, source) = (s.node(&node).unwrap(), s.node(&source).unwrap());
        s.constraints.push(NodeConstraintRow {
            node,
            source,
            kind: TWIST,
            axis: 1,
            weight,
        });
    };
    for side in ["l", "r"] {
        for k in 1..=4 {
            let share = 0.2 * k as f32;
            drive(
                format!("{side}_lowarm_twist{k}_proc"),
                format!("{side}_wrist"),
                share,
            );
            drive(
                format!("{side}_lowleg_twist{k}_proc"),
                format!("{side}_talocrural"),
                share,
            );
        }
        for (k, share) in [-1.0, -0.75, -0.5, -0.25].into_iter().enumerate() {
            drive(
                format!("{side}_uparm_twist{k}_proc"),
                format!("{side}_uparm"),
                share,
            );
            drive(
                format!("{side}_upleg_twist{k}_proc"),
                format!("{side}_upleg"),
                share,
            );
        }
    }
    drive("c_neck_twist0_proc".into(), "c_neck".into(), -1.0);
    drive("c_neck_twist1_proc".into(), "c_neck".into(), -0.5);
}
