//! Origin Engine asset conformance and normalization (`og-conform`):
//! platform-agnostic 4-stage pipeline (`AssetBrief -> Normalize -> AssetQaFacts -> Provenance`),
//! canonical in-memory [`CookModelIr`] (zero GLB round-trips), static+skinned 3D normalization,
//! deterministic ITU-R BS.1770-4 audio normalization, VFX flipbook QA, and material synthesis.

pub mod audio;
pub mod brief;
pub mod materials;
pub mod mesh;
pub mod model_ir;
pub mod model_normalize;
pub mod provenance;
pub mod qa;
pub mod texture2d;
pub mod vfx;

pub use brief::{AssetBrief, AudioUsage, FrontAxis, PivotSpec, RigExpectation};
pub use model_ir::{
    CookModelIr, IrAnchor, IrClip, IrFoliageData, IrImage, IrInstance, IrLight, IrMaterial,
    IrMaterialVariant, IrMesh, IrMorphTarget, IrNode, IrPrimitive, IrScene, IrSkin,
};
pub use model_normalize::{ModelNormalizeSpec, normalize_ir};
pub use provenance::{AssetProvenance, ProvenanceStore};
pub use qa::{AssetQaFacts, measure_model_qa, measure_texture_qa};

/// A decoded RGBA8 image shared across conformance and cook pipelines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{AudioNormalizeSpec, normalize_audio};
    use crate::vfx::{VfxNormalizeSpec, normalize_vfx_flipbook};

    #[test]
    fn brief_normalize_qa_and_provenance() {
        // 1. Skinned CookModelIr normalization (scale, floor pivot, IBM update, weight renorm).
        let mut ir = CookModelIr::from_raw_mesh(
            "hero",
            vec![[0.0, 2.0, 0.0], [1.0, 2.0, 0.0], [0.0, 6.0, 0.0]],
            Vec::new(),
            Vec::new(),
            vec![0, 1, 2],
        );
        ir.primitives[0].joints = vec![[0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]];
        // Include an unnormalized weight and a zero-weight vertex to test repair.
        ir.primitives[0].weights = vec![
            [2.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.0],
            [0.25, 0.75, 0.0, 0.0],
        ];
        ir.nodes.push(IrNode {
            name: "Hips".into(),
            parent: None,
            mesh: None,
            skin: None,
            translation: [0.0, 2.0, 0.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
            visible: true,
        });
        ir.skins.push(IrSkin {
            name: "rig".into(),
            joints: vec![1],
            joint_names: vec!["Hips".into()],
            inverse_bind_matrices: vec![
                glam::Mat4::from_translation(glam::Vec3::new(0.0, -2.0, 0.0)).to_cols_array_2d(),
            ],
            skeleton_root: Some(1),
        });

        let qa = normalize_ir(
            &mut ir,
            &ModelNormalizeSpec {
                target_height_m: Some(2.0),
                pivot: PivotSpec::FloorCenter,
                front_axis: FrontAxis::PosZ,
                rig_kind: RigExpectation::Humanoid,
                renormalize_weights: true,
            },
        );
        match qa {
            AssetQaFacts::Model3D {
                bounds_min,
                bounds_max,
                unnormalized_weight_vertices,
                missing_humanoid_bones,
                ..
            } => {
                assert!(
                    bounds_min[1].abs() < 1e-4,
                    "FloorCenter must put min_y at 0"
                );
                assert!(((bounds_max[1] - bounds_min[1]) - 2.0).abs() < 1e-4);
                assert_eq!(unnormalized_weight_vertices, 0);
                assert!(
                    !missing_humanoid_bones.is_empty(),
                    "1-bone rig must report missing core humanoid bones objectively"
                );
            }
            _ => panic!("expected Model3D QA facts"),
        }

        // 2. Deterministic ITU-R BS.1770-4 audio normalization + loop seam QA.
        let sr = 48_000u32;
        let mut pcm: Vec<f32> = (0..sr)
            .map(|i| {
                0.05 * og_core::math::sin(
                    2.0 * core::f32::consts::PI * 440.0 * i as f32 / sr as f32,
                )
            })
            .collect();
        let aqa = normalize_audio(
            &mut pcm,
            sr,
            1,
            &AudioNormalizeSpec {
                target_lufs: -16.0,
                target_peak_dbfs: -1.0,
                loopable: true,
                trim_silence: false,
                silence_threshold_dbfs: -55.0,
                loop_crossfade_ms: 10.0,
            },
        );
        match aqa {
            AssetQaFacts::Audio {
                peak_dbfs_after,
                integrated_lufs_after,
                ..
            } => {
                assert!(
                    peak_dbfs_after <= -0.9,
                    "peak limiter must enforce ceiling, got {peak_dbfs_after}"
                );
                assert!(
                    (integrated_lufs_after - (-16.0)).abs() < 3.0,
                    "LUFS should converge near target, got {integrated_lufs_after}"
                );
            }
            _ => panic!("expected Audio QA facts"),
        }

        // 3. VFX flipbook QA.
        let mut sheet = Image {
            width: 32,
            height: 32,
            rgba: vec![200u8; 32 * 32 * 4],
        };
        let vqa = normalize_vfx_flipbook(
            &mut sheet,
            &VfxNormalizeSpec {
                grid: [2, 2],
                frame_px: 16,
                loopable: true,
                premultiply_alpha: true,
            },
        );
        assert!(matches!(
            vqa,
            AssetQaFacts::VfxFlipbook {
                frames: 4,
                empty_frames: 0,
                ..
            }
        ));

        // 4. Provenance binary round-trip.
        let mut store = ProvenanceStore::default();
        store.record(AssetProvenance {
            asset_id: "base/models/hero".into(),
            source_blake3: "deadbeef".into(),
            brief_blake3: Some("cafebabe".into()),
            generator_tag: Some("procedural".into()),
            normalized_by_cook_area: "model@v2".into(),
        });
        let encoded = store.to_bytes();
        let decoded = ProvenanceStore::from_bytes(&encoded).expect("decode ProvenanceStore");
        assert_eq!(decoded.records.len(), 1);
        assert!(decoded.get("base/models/hero").is_some());
    }
}
