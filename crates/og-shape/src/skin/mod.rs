//! Preview imported skinned meshes at rest or at a frame of an animation.

mod mat;

use std::fmt;

use crate::math::{DVec3, Frame};
use crate::mesh::skin::{Mat4, frame_inverse_matrix, frame_matrix, mat_mul as mul};
use crate::mesh::{Skin, SkinError, Solid};
use mat::{apply, turn};

/// Why a mesh could not be posed.
#[derive(Clone, Debug, PartialEq)]
pub enum RigError {
    /// A value was NaN or infinite where it must be finite (named).
    NotFinite(String),
    /// The solid has no skin to pose or measure.
    NotSkinned,
    /// A pose names a bone the skin lacks; then the bones there are.
    NoSuchBone(String, Vec<String>),
    /// A turn's axis has no length (its bone named).
    NoAxis(String),
    /// The skin itself is not valid.
    Skin(SkinError),
}

impl From<SkinError> for RigError {
    fn from(e: SkinError) -> Self {
        RigError::Skin(e)
    }
}

impl fmt::Display for RigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RigError::NotFinite(w) => write!(f, "{w} must be finite"),
            RigError::NotSkinned => f.write_str("the solid has no skin"),
            RigError::NoSuchBone(n, a) => {
                write!(f, "no bone is named {n:?}; bones: {}", a.join(", "))
            }
            RigError::NoAxis(n) => write!(f, "a turn of bone {n:?} has an axis of zero length"),
            RigError::Skin(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for RigError {}

/// A turn of one bone about its pivot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turn {
    /// The bone's name.
    pub bone: String,
    /// The axis, in the bone's rest axes; zero is its +Z.
    pub axis: DVec3,
    /// Radians, right-handed about the axis.
    pub angle: f64,
}

/// A pose: bone turns, applied in order (several on one bone compose).
/// Bones not named stay at rest relative to their parent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pose {
    /// The turns.
    pub turns: Vec<Turn>,
}

/// Each bone's skinning matrix for the pose: solid coordinates at rest to
/// solid coordinates posed (`posed world · inverse bind`). At rest every
/// matrix of a bone built from its rest frame is the identity (to
/// rounding).
pub fn skin_matrices(skin: &Skin, pose: &Pose) -> Result<Vec<Mat4>, RigError> {
    let n = skin.bones.len();
    let mut motion: Vec<Mat4> = vec![frame_matrix(&Frame::IDENTITY); n];
    for t in &pose.turns {
        let Some(b) = skin.bone(&t.bone) else {
            return Err(RigError::NoSuchBone(
                t.bone.clone(),
                skin.bones.iter().map(|b| b.name.clone()).collect(),
            ));
        };
        if !t.axis.is_finite() || !t.angle.is_finite() {
            return Err(RigError::NotFinite(format!("a turn of bone {:?}", t.bone)));
        }
        let axis = if t.axis == DVec3::ZERO {
            DVec3::Z
        } else {
            t.axis
        };
        let len = axis.length();
        if len == 0.0 || !len.is_finite() {
            return Err(RigError::NoAxis(t.bone.clone()));
        }
        motion[b as usize] = mul(&motion[b as usize], &turn(axis / len, t.angle));
    }
    let mut world: Vec<Mat4> = Vec::with_capacity(n);
    for (i, b) in skin.bones.iter().enumerate() {
        // Rest relative to the parent, then the bone's own motion.
        let local = mul(&frame_matrix(&b.rest), &motion[i]);
        let w = match b.parent {
            Some(p) => {
                let p = p as usize;
                if p >= i {
                    return Err(SkinError::BadParent(b.name.clone()).into());
                }
                let rel = mul(&frame_inverse_matrix(&skin.bones[p].rest), &local);
                mul(&world[p], &rel)
            }
            None => local,
        };
        world.push(w);
    }
    Ok(world
        .iter()
        .zip(&skin.bones)
        .map(|(w, b)| mul(w, &b.inverse_bind))
        .collect())
}

/// The posed mesh: every vertex moved by `Σ weight · skinning matrix`
/// (linear blend skinning). Vertex `i` of the result is vertex `i` of
/// `s`, and triangles, surfaces and names are kept, so the result can be
/// previewed and measured against the rest mesh. It is a snapshot: it
/// carries no skin.
pub fn pose(s: &Solid, pose: &Pose) -> Result<Solid, RigError> {
    let skin = s.skin.as_ref().ok_or(RigError::NotSkinned)?;
    pose_by(s, &skin_matrices(skin, pose)?)
}

/// The mesh moved by skinning matrices given outright, one a bone (a
/// file's clip at a time, `SkinClip::at`), as [`pose`] moves it by a
/// pose's: a snapshot without a skin.
pub fn pose_by(s: &Solid, matrices: &[Mat4]) -> Result<Solid, RigError> {
    let skin = s.skin.as_ref().ok_or(RigError::NotSkinned)?;
    skin.check(s.positions.len())?;
    if matrices.len() != skin.bones.len() {
        return Err(RigError::NotFinite(format!(
            "{} matrices for {} bones",
            matrices.len(),
            skin.bones.len()
        )));
    }
    // Morph targets first, at their rest weights, then the bones.
    let mut out = s.morphed(&[]);
    out.skin = None;
    for (p, w) in out.positions.iter_mut().zip(&skin.weights) {
        let rest = *p;
        let mut q = DVec3::ZERO;
        for (b, x) in w.pairs() {
            q += apply(&matrices[b as usize], rest) * x;
        }
        *p = q;
    }
    Ok(out)
}
