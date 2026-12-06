//! Origin Engine timelines and paths (docs/design.md §2.7, "Timeline and
//! paths"): the data and the evaluation, with no ECS. og-runtime owns the
//! `og.path` and `og.timeline` systems that apply them to a world; og-cook
//! consumes TS timeline declarations (importing caption files) into blobs.
//!
//! - [`Path`]: an arc-length spline (`catmullRom`, `bezier`, `linear`),
//!   sampled by a 0..1 parameter into a position, tangent and up, measured,
//!   and searched for the point nearest another.
//! - [`Timeline`]: the native tracks and their binary blob codec;
//!   its tracks (camera, transform, animation, audio, music,
//!   caption, event, transition, marker, scene and the rest) hold keys at
//!   times.
//! - [`eval`]: every value a track sets as a function of the time alone, so
//!   seeking is exact.
//! - [`captions`]: `.srt` cues and word-timestamp `.json` (the cook's import).
//! - [`segment`]: a timeline as og.flow's segment (its own video track and
//!   the markers that time its choice window).
//!
//! Only `+ − × ÷`, `sqrt` and og-core's deterministic trigonometry: the same
//! bits on every host.

pub mod captions;
pub mod eval;
mod model;
mod path;
pub mod segment;

pub use model::*;
pub use path::{Nearest, Path, PathDesc, PathKind, PathSample, SAMPLES, up_of};

/// Standard material and UV controls a timeline drives; all other material
/// track names address shader parameters. Shared by author validation and
/// presentation, not inferred from the full material's reflected layout.
pub const MATERIAL_FIELDS: &[&str] = &[
    "color",
    "metalness",
    "roughness",
    "emissive",
    "emissiveIntensity",
    "opacity",
    "transparent",
    "alphaTest",
    "envMapIntensity",
    "normalScale",
    "aoMapIntensity",
    "rimColor",
    "rimIntensity",
    "rimPower",
    "flashColor",
    "flash",
    "dissolve",
    "dissolveEdgeColor",
    "dissolveEdgeWidth",
    "dissolveScale",
    "outlineColor",
    "outlineWidth",
    "clearcoat",
    "clearcoatRoughness",
    "sheen",
    "sheenColor",
    "sheenRoughness",
    "transmission",
    "thickness",
    "attenuationDistance",
    "attenuationColor",
    "ior",
    "iridescence",
    "anisotropy",
    "anisotropyRotation",
    "mapOffset",
    "mapRepeat",
    "mapRotation",
];

#[cfg(test)]
mod tests {
    use super::*;
    use og_core::glam::Vec3;

    #[test]
    fn linear_path_samples_by_arc_length_and_finds_nearest() {
        let path = Path::new(PathDesc {
            points: vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(10.0, 0.0, 0.0),
                Vec3::new(10.0, 0.0, 10.0),
            ],
            closed: false,
            kind: PathKind::Linear,
            tension: 0.5,
        })
        .expect("valid linear path");
        assert!((path.length() - 20.0).abs() < 1e-4);
        let start = path.sample(0.0);
        let mid = path.sample(0.5);
        let end = path.sample(1.0);
        assert!((start.position - Vec3::new(0.0, 0.0, 0.0)).length() < 1e-4);
        assert!((mid.position - Vec3::new(10.0, 0.0, 0.0)).length() < 1e-4);
        assert!((end.position - Vec3::new(10.0, 0.0, 10.0)).length() < 1e-4);
        let near = path.nearest(Vec3::new(5.0, 2.0, 0.0));
        assert!((near.position - Vec3::new(5.0, 0.0, 0.0)).length() < 0.25);
        assert!((near.distance - 2.0).abs() < 0.25);
    }

    #[test]
    fn path_rejects_non_finite_and_too_few_points() {
        assert!(
            Path::new(PathDesc {
                points: vec![Vec3::new(f32::NAN, 0.0, 0.0), Vec3::X],
                kind: PathKind::Linear,
                ..Default::default()
            })
            .is_err()
        );
        assert!(
            Path::new(PathDesc {
                points: vec![Vec3::ZERO],
                kind: PathKind::Linear,
                ..Default::default()
            })
            .is_err()
        );
    }
}
