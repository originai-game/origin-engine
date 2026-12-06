//! Platform-agnostic Stage 1 `AssetBrief` contract (RFC-05 §3.4.1).
//!
//! The engine emits structured briefs describing what an asset must satisfy;
//! external platforms or authors supply raw files; the engine never names a
//! platform or third-party generative model.

use serde::{Deserialize, Serialize};

/// Pivot placement rule for normalized 3D models.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PivotSpec {
    #[default]
    FloorCenter,
    BoundsCenter,
    Origin,
}

/// Canonical forward axis (`+Z` default across the engine).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrontAxis {
    #[default]
    PosZ,
    NegZ,
    PosX,
    NegX,
}

/// Rig expectation for a 3D model brief.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RigExpectation {
    #[default]
    Static,
    Humanoid,
    GenericSkinned,
}

/// Intended audio playback category for loudness & seam conformance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioUsage {
    #[default]
    SfxOneShot,
    LoopAmbience,
    Music,
    Voice,
}

/// Platform-agnostic Stage 1 brief covering textures/materials, static & skinned
/// 3D models, audio, and VFX flipbooks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AssetBrief {
    TextureMaterial {
        id: String,
        target_path: String,
        subject: String,
        meters: [f32; 2],
        seamless_axes: [bool; 2],
        de_light: bool,
        relief_strength: f32,
    },
    Model3D {
        id: String,
        target_path: String,
        subject: String,
        target_height_m: Option<f32>,
        pivot: PivotSpec,
        front_axis: FrontAxis,
        rig_kind: RigExpectation,
        triangle_budget: u32,
    },
    Audio {
        id: String,
        target_path: String,
        subject: String,
        usage: AudioUsage,
        target_lufs: f32,
        target_peak_dbfs: f32,
        loopable: bool,
    },
    VfxFlipbook {
        id: String,
        target_path: String,
        subject: String,
        grid: [u32; 2],
        frame_px: u32,
        loopable: bool,
        premultiply_alpha: bool,
    },
}

impl AssetBrief {
    pub fn id(&self) -> &str {
        match self {
            AssetBrief::TextureMaterial { id, .. }
            | AssetBrief::Model3D { id, .. }
            | AssetBrief::Audio { id, .. }
            | AssetBrief::VfxFlipbook { id, .. } => id,
        }
    }

    pub fn target_path(&self) -> &str {
        match self {
            AssetBrief::TextureMaterial { target_path, .. }
            | AssetBrief::Model3D { target_path, .. }
            | AssetBrief::Audio { target_path, .. }
            | AssetBrief::VfxFlipbook { target_path, .. } => target_path,
        }
    }

    /// Deterministic BLAKE3 digest of this brief for provenance tracking.
    pub fn blake3_hex(&self) -> String {
        let mut h = blake3::Hasher::new();
        match self {
            AssetBrief::TextureMaterial {
                id,
                target_path,
                subject,
                meters,
                seamless_axes,
                de_light,
                relief_strength,
            } => {
                h.update(b"texture_material\0");
                h.update(id.as_bytes());
                h.update(b"\0");
                h.update(target_path.as_bytes());
                h.update(b"\0");
                h.update(subject.as_bytes());
                for m in meters {
                    h.update(&m.to_le_bytes());
                }
                h.update(&[
                    u8::from(seamless_axes[0]),
                    u8::from(seamless_axes[1]),
                    u8::from(*de_light),
                ]);
                h.update(&relief_strength.to_le_bytes());
            }
            AssetBrief::Model3D {
                id,
                target_path,
                subject,
                target_height_m,
                pivot,
                front_axis,
                rig_kind,
                triangle_budget,
            } => {
                h.update(b"model3d\0");
                h.update(id.as_bytes());
                h.update(b"\0");
                h.update(target_path.as_bytes());
                h.update(b"\0");
                h.update(subject.as_bytes());
                h.update(&target_height_m.unwrap_or(-1.0).to_le_bytes());
                h.update(&[*pivot as u8, *front_axis as u8, *rig_kind as u8]);
                h.update(&triangle_budget.to_le_bytes());
            }
            AssetBrief::Audio {
                id,
                target_path,
                subject,
                usage,
                target_lufs,
                target_peak_dbfs,
                loopable,
            } => {
                h.update(b"audio\0");
                h.update(id.as_bytes());
                h.update(b"\0");
                h.update(target_path.as_bytes());
                h.update(b"\0");
                h.update(subject.as_bytes());
                h.update(&[*usage as u8, u8::from(*loopable)]);
                h.update(&target_lufs.to_le_bytes());
                h.update(&target_peak_dbfs.to_le_bytes());
            }
            AssetBrief::VfxFlipbook {
                id,
                target_path,
                subject,
                grid,
                frame_px,
                loopable,
                premultiply_alpha,
            } => {
                h.update(b"vfx_flipbook\0");
                h.update(id.as_bytes());
                h.update(b"\0");
                h.update(target_path.as_bytes());
                h.update(b"\0");
                h.update(subject.as_bytes());
                h.update(&grid[0].to_le_bytes());
                h.update(&grid[1].to_le_bytes());
                h.update(&frame_px.to_le_bytes());
                h.update(&[u8::from(*loopable), u8::from(*premultiply_alpha)]);
            }
        }
        h.finalize().to_hex().to_string()
    }
}
