//! If the sampled keys were looped, what would change at the join?
//! SkinClip carries neither playback intent nor the source curve tangents.

use super::{object, string};
use glam::{DMat4, DQuat, DVec3};
use og_shape::mesh::skin::{Mat4, Skin, SkinClip, affine_inverse, mat_mul};
use og_shape_tools::Imported;
use serde::Serialize;

/// Keep file order and the first occurrence's metadata, but consider every
/// part's own keys: a name can be shared by different skins or a morph.
pub(super) fn clips(model: &Imported) -> Vec<String> {
    let mut reports: Vec<(&SkinClip, Seam)> = Vec::new();
    for part in &model.parts {
        for clip in &part.clips {
            let index = reports
                .iter()
                .position(|(c, _)| c.name == clip.name)
                .unwrap_or_else(|| {
                    reports.push((clip, Seam::default()));
                    reports.len() - 1
                });
            if let Some(skin) = &part.solid.skin {
                reports[index].1.measure(&part.name, skin, clip);
            }
        }
    }
    reports
        .into_iter()
        .map(|(clip, seam)| {
            let mut fields = vec![
                ("name", string(&clip.name)),
                ("duration", clip.duration().to_string()),
                ("keys", clip.times.len().to_string()),
            ];
            if seam.root_displacement_mm.is_some() || seam.local_translation_mm.is_some() {
                fields.push(("loop_seam", serde_json::json!(seam).to_string()));
            }
            object(&fields)
        })
        .collect()
}

#[derive(Serialize)]
struct Peak<'a> {
    part: &'a str,
    bone: &'a str,
    value: f64,
}

#[derive(Default, Serialize)]
struct Seam<'a> {
    local_rotation_deg: Option<Peak<'a>>,
    local_translation_mm: Option<Peak<'a>>,
    root_displacement_mm: Option<Peak<'a>>,
    local_velocity_jump_mm_per_s: Option<Peak<'a>>,
    local_angular_velocity_jump_deg_per_s: Option<Peak<'a>>,
}

impl<'a> Seam<'a> {
    fn measure(&mut self, part: &'a str, skin: &'a Skin, clip: &SkinClip) {
        let times = &clip.times;
        if times.len() < 2 || clip.poses.len() != times.len() {
            return;
        }
        let last = times.len() - 1;
        for (i, bone) in skin.bones.iter().enumerate() {
            let peak = |slot: &mut Option<Peak<'a>>, value: f64| {
                if value.is_finite() && slot.as_ref().is_none_or(|p| value > p.value) {
                    *slot = Some(Peak {
                        part,
                        bone: &bone.name,
                        value,
                    });
                }
            };
            let key = |k: usize| local(skin, &clip.poses[k], i);
            let (Some(a), Some(b)) = (key(0), key(last)) else {
                continue;
            };
            // A root's net travel may be deliberate locomotion. Don't let
            // it hide a child's offset. Both contribute to velocity jumps.
            let offset = if bone.parent.is_none() {
                &mut self.root_displacement_mm
            } else {
                &mut self.local_translation_mm
            };
            peak(offset, a.position.distance(b.position));
            if let (Some(start), Some(end)) = (a.rotation, b.rotation) {
                peak(
                    &mut self.local_rotation_deg,
                    turn(start, end).length().to_degrees(),
                );
            }

            // Compare the first and last interval vectors, not speeds.
            // Two keys give only one interval, not two independent slopes.
            let dt = times[1] - times[0];
            let tail = times[last] - times[last - 1];
            if last < 2 || dt <= 0.0 || tail <= 0.0 {
                continue;
            }
            let (Some(next), Some(prev)) = (key(1), key(last - 1)) else {
                continue;
            };
            let outgoing = (next.position - a.position) / dt;
            let incoming = (b.position - prev.position) / tail;
            peak(
                &mut self.local_velocity_jump_mm_per_s,
                outgoing.distance(incoming),
            );
            if let (Some(q0), Some(q1), Some(q2), Some(q3)) =
                (a.rotation, next.rotation, prev.rotation, b.rotation)
            {
                let jump = turn(q0, q1) / dt - turn(q2, q3) / tail;
                peak(
                    &mut self.local_angular_velocity_jump_deg_per_s,
                    jump.length().to_degrees(),
                );
            }
        }
    }
}

struct Local {
    position: DVec3,
    rotation: Option<DQuat>,
}

/// Undo skinning's inverse bind, then remove the animated parent, as in
/// glTF export. A flattened bone can still have a measurable translation.
fn local(skin: &Skin, pose: &[Mat4], i: usize) -> Option<Local> {
    let world = |j: usize| {
        let bind = affine_inverse(&skin.bones.get(j)?.inverse_bind)?;
        Some(mat_mul(pose.get(j)?, &bind))
    };
    let mut m = world(i)?;
    if let Some(parent) = skin.bones[i].parent {
        m = mat_mul(&affine_inverse(&world(parent as usize)?)?, &m);
    }
    let matrix = DMat4::from_cols_array(&m);
    let det = matrix.determinant();
    let rotation = (det.is_finite() && det != 0.0 && matrix.is_finite())
        .then(|| matrix.to_scale_rotation_translation().1.normalize());
    Some(Local {
        position: matrix.w_axis.truncate(),
        rotation,
    })
}

/// Shortest rotation vector in the parent's axes. Pick the same hemisphere
/// for q and -q, breaking a half-turn tie by the first nonzero axis.
fn turn(from: DQuat, to: DQuat) -> DVec3 {
    let q = to * from.conjugate();
    let axis = DVec3::new(q.x, q.y, q.z);
    let Some(unit) = axis.try_normalize() else {
        return DVec3::ZERO;
    };
    let flip = [q.w, q.x, q.y, q.z]
        .into_iter()
        .find(|&x| x != 0.0)
        .is_some_and(|x| x < 0.0);
    let angle = 2.0 * axis.length().atan2(q.w.abs());
    unit * if flip { -angle } else { angle }
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_shape::math::Frame;
    use og_shape::mesh::{Bone, Solid};
    use og_shape_tools::ImportedPart;
    use serde_json::{Value, json};

    #[test]
    fn seam_turn_is_invariant_to_quaternion_sign() {
        let a = DQuat::from_rotation_z(170_f64.to_radians());
        let b = DQuat::from_rotation_z(-170_f64.to_radians());
        for step in [turn(a, b), turn(-a, b), turn(a, -b)] {
            assert!((step.z.to_degrees() - 20.0).abs() < 1e-10);
        }
        assert_eq!(turn(a, -a), DVec3::ZERO);
    }

    #[test]
    fn seam_separates_root_travel_from_local_motion_across_parts() {
        let root = DMat4::from_rotation_translation(
            DQuat::from_rotation_z(45_f64.to_radians()),
            DVec3::X * 500.0,
        );
        let wrist = DMat4::from_rotation_translation(
            DQuat::from_rotation_z(90_f64.to_radians()),
            DVec3::X * 110.0,
        );
        let bind = DMat4::from_translation(DVec3::X * 100.0);
        let clip = SkinClip {
            name: "reach".into(),
            times: vec![0.0, 1.0],
            poses: vec![
                vec![DMat4::IDENTITY.to_cols_array(); 2],
                vec![
                    root.to_cols_array(),
                    (root * wrist * bind.inverse()).to_cols_array(),
                ],
            ],
            ..Default::default()
        };
        let skin = Skin {
            bones: vec![
                Bone::new("hips", None, Frame::IDENTITY),
                Bone::new(
                    "wrist",
                    Some(0),
                    Frame {
                        origin: DVec3::X * 100.0,
                        ..Frame::IDENTITY
                    },
                ),
            ],
            ..Default::default()
        };
        let model = Imported {
            parts: vec![
                ImportedPart {
                    name: "face".into(),
                    clips: vec![SkinClip {
                        name: "reach".into(),
                        times: clip.times.clone(),
                        poses: vec![vec![]; 2],
                        morphs: vec![vec![0.0], vec![1.0]],
                    }],
                    ..Default::default()
                },
                ImportedPart {
                    name: "body".into(),
                    solid: Solid {
                        skin: Some(skin),
                        ..Default::default()
                    },
                    clips: vec![clip],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let report: Value = serde_json::from_str(&super::super::imported("glb", &model)).unwrap();
        assert_eq!(report["clips"].as_array().unwrap().len(), 1);
        let seam = &report["clips"][0]["loop_seam"];
        assert_eq!(
            seam["root_displacement_mm"],
            json!({"part":"body", "bone":"hips", "value":500.0})
        );
        for (key, expected) in [("local_rotation_deg", 90.0), ("local_translation_mm", 10.0)] {
            assert_eq!(seam[key]["bone"], "wrist");
            assert!((seam[key]["value"].as_f64().unwrap() - expected).abs() < 1e-10);
        }
        assert!(seam["local_velocity_jump_mm_per_s"].is_null());
        assert!(seam["local_angular_velocity_jump_deg_per_s"].is_null());
    }

    #[test]
    fn closed_pose_can_reverse_velocity_on_uneven_keys() {
        let skin = Skin {
            bones: vec![Bone::new("root", None, Frame::IDENTITY)],
            ..Default::default()
        };
        let mid = DMat4::from_rotation_translation(
            DQuat::from_rotation_x(30_f64.to_radians()),
            DVec3::Y * 20.0,
        );
        let clip = SkinClip {
            times: vec![0.0, 0.5, 1.5],
            poses: [DMat4::IDENTITY, mid, DMat4::IDENTITY]
                .map(|m| vec![m.to_cols_array()])
                .into(),
            ..Default::default()
        };
        let mut seam = Seam::default();
        seam.measure("body", &skin, &clip);
        assert_eq!(seam.local_rotation_deg.unwrap().value, 0.0);
        assert_eq!(seam.root_displacement_mm.unwrap().value, 0.0);
        assert_eq!(seam.local_velocity_jump_mm_per_s.unwrap().value, 60.0);
        assert!((seam.local_angular_velocity_jump_deg_per_s.unwrap().value - 90.0).abs() < 1e-10);
    }
}
