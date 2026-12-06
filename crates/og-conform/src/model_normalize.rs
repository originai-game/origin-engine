//! Stage 2 in-memory 3D model normalization (`normalize_ir`) supporting both
//! **static** and **skinned** models on [`CookModelIr`] with zero GLB round-trips.
//!
//! Performs:
//! - Front-axis alignment into canonical `+Z-front`, `+Y-up`, metres.
//! - Target-height scaling and pivot placement (`FloorCenter`, `BoundsCenter`, `Origin`).
//! - Consistent skinning transform: updates `inverse_bind_matrices`, root joint
//!   translations, and animation translation keyframes by the exact same affine matrix.
//! - 4-channel bone weight renormalization (`sum(w) = 1.0`), zero-weight repair,
//!   and objective [`AssetQaFacts::Model3D`] measurement.

use crate::brief::{FrontAxis, PivotSpec, RigExpectation};
use crate::model_ir::{CookModelIr, IrChannelPath};
use crate::qa::{AssetQaFacts, measure_model_qa};
use glam::{Mat4, Quat, Vec3};

/// Normalization parameters for [`normalize_ir`].
#[derive(Clone, Debug)]
pub struct ModelNormalizeSpec {
    pub target_height_m: Option<f32>,
    pub pivot: PivotSpec,
    pub front_axis: FrontAxis,
    pub rig_kind: RigExpectation,
    pub renormalize_weights: bool,
}

impl Default for ModelNormalizeSpec {
    fn default() -> Self {
        Self {
            target_height_m: None,
            pivot: PivotSpec::FloorCenter,
            front_axis: FrontAxis::PosZ,
            rig_kind: RigExpectation::Static,
            renormalize_weights: true,
        }
    }
}

/// Normalizes `ir` in place (static or skinned) and returns purely objective
/// [`AssetQaFacts::Model3D`].
pub fn normalize_ir(ir: &mut CookModelIr, spec: &ModelNormalizeSpec) -> AssetQaFacts {
    let rot_y = match spec.front_axis {
        FrontAxis::PosZ => Quat::IDENTITY,
        FrontAxis::NegZ => Quat::from_xyzw(0.0, 1.0, 0.0, 0.0), // 180 deg about +Y
        FrontAxis::PosX => Quat::from_xyzw(
            0.0,
            -std::f32::consts::FRAC_1_SQRT_2,
            0.0,
            std::f32::consts::FRAC_1_SQRT_2,
        ),
        FrontAxis::NegX => Quat::from_xyzw(
            0.0,
            std::f32::consts::FRAC_1_SQRT_2,
            0.0,
            std::f32::consts::FRAC_1_SQRT_2,
        ),
    };

    // Step 1: rotate geometry into canonical +Z front if needed.
    if rot_y != Quat::IDENTITY {
        let rot_mat = Mat4::from_quat(rot_y);
        let rot_inv = rot_mat.inverse();
        apply_affine_to_ir(ir, rot_mat, rot_inv, 1.0, rot_y, Vec3::ZERO);
    }

    // Step 2: compute target scale and pivot translation from post-rotation bounds.
    let (mn, mx) = ir.bounds();
    let height = (mx[1] - mn[1]).max(0.0);
    let scale = match spec.target_height_m {
        Some(target) if target > 0.0 && height > 1e-6 => target / height,
        _ => 1.0,
    };

    let scaled_min = Vec3::from_array(mn) * scale;
    let scaled_max = Vec3::from_array(mx) * scale;
    let offset = match spec.pivot {
        PivotSpec::FloorCenter => Vec3::new(
            -0.5 * (scaled_min.x + scaled_max.x),
            -scaled_min.y,
            -0.5 * (scaled_min.z + scaled_max.z),
        ),
        PivotSpec::BoundsCenter => -0.5 * (scaled_min + scaled_max),
        PivotSpec::Origin => Vec3::ZERO,
    };

    if (scale - 1.0).abs() > 1e-6 || offset.length_squared() > 1e-12 {
        let mat = Mat4::from_translation(offset) * Mat4::from_scale(Vec3::splat(scale));
        let inv = mat.inverse();
        apply_affine_to_ir(ir, mat, inv, scale, Quat::IDENTITY, offset);
    }

    // Step 3: renormalize bone weights on all skinned primitives.
    if spec.renormalize_weights {
        for prim in &mut ir.primitives {
            if !prim.is_skinned() {
                continue;
            }
            for w in &mut prim.weights {
                for c in w.iter_mut() {
                    if !c.is_finite() || *c < 0.0 {
                        *c = 0.0;
                    }
                }
                let sum = w[0] + w[1] + w[2] + w[3];
                if sum > 1e-6 {
                    let inv = 1.0 / sum;
                    w[0] *= inv;
                    w[1] *= inv;
                    w[2] *= inv;
                    w[3] *= inv;
                } else {
                    // Repair zero-weight vertex cleanly to primary joint slot.
                    *w = [1.0, 0.0, 0.0, 0.0];
                }
            }
        }
    }

    ir.refresh_all_geometry_hashes();
    measure_model_qa(ir, spec.rig_kind == RigExpectation::Humanoid)
}

fn apply_affine_to_ir(
    ir: &mut CookModelIr,
    mat: Mat4,
    inv_mat: Mat4,
    uniform_scale: f32,
    rot: Quat,
    offset: Vec3,
) {
    for prim in &mut ir.primitives {
        for p in &mut prim.positions {
            *p = mat.transform_point3(Vec3::from_array(*p)).to_array();
        }
        if rot != Quat::IDENTITY {
            for n in &mut prim.normals {
                *n = (rot * Vec3::from_array(*n)).normalize_or_zero().to_array();
            }
            for t in &mut prim.tangents {
                let v = (rot * Vec3::new(t[0], t[1], t[2])).normalize_or_zero();
                *t = [v.x, v.y, v.z, t[3]];
            }
        }
    }

    for anchor in &mut ir.semantic_anchors {
        anchor.position = mat
            .transform_point3(Vec3::from_array(anchor.position))
            .to_array();
        if rot != Quat::IDENTITY {
            anchor.normal = (rot * Vec3::from_array(anchor.normal))
                .normalize_or_zero()
                .to_array();
        }
    }

    // Update inverse bind matrices for skinned models: M_ibm' = M_ibm * M^{-1}.
    for skin in &mut ir.skins {
        for ibm in &mut skin.inverse_bind_matrices {
            let m = Mat4::from_cols_array_2d(ibm);
            *ibm = (m * inv_mat).to_cols_array_2d();
        }
    }

    // Scale/offset root node translations and scale animation translation keyframes.
    for node in &mut ir.nodes {
        let t = Vec3::from_array(node.translation);
        if node.parent.is_none() {
            node.translation = (rot * (t * uniform_scale) + offset).to_array();
            if rot != Quat::IDENTITY {
                let q = Quat::from_array(node.rotation);
                node.rotation = (rot * q).normalize().to_array();
            }
        } else {
            node.translation = (t * uniform_scale).to_array();
        }
    }

    for clip in &mut ir.animations {
        for ch in &mut clip.channels {
            if ch.path == IrChannelPath::Translation {
                let is_root = ir
                    .nodes
                    .get(ch.node as usize)
                    .is_some_and(|n| n.parent.is_none());
                for triple in ch.values.as_chunks_mut::<3>().0 {
                    let v = Vec3::new(triple[0], triple[1], triple[2]);
                    let next = if is_root {
                        rot * (v * uniform_scale) + offset
                    } else {
                        v * uniform_scale
                    };
                    triple[0] = next.x;
                    triple[1] = next.y;
                    triple[2] = next.z;
                }
            }
        }
    }
}
