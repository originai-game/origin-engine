//! How an effect draws ([`FxLook`]): particles, effect materials, effect
//! meshes, trails, beams and ribbons share it.
//!
//! The ordered looks (emissive, medium, surface) are premultiplied: each
//! fragment gives the light it sends to the eye (`rgb`, already times its
//! coverage) and the share of what lies behind it hides (`a`). They are
//! composited in depth order with every other blended surface (the main
//! camera's order-independent pass, `docs/design.md` §2.6), so smoke in
//! front of a fire dims it and a spark behind smoke shows through it.
//! Multiply and subtract are order-free and go over the composite; a
//! distortion bends the image last.

use glam::Vec3;

/// `rgb` turned `a` radians about the grey axis (Rodrigues): `hue_rotate`
/// in `color.wgsl`, for the colours drawn without a shader to turn them.
pub fn hue_rotated(rgb: Vec3, a: f32) -> Vec3 {
    if a == 0.0 {
        return rgb;
    }
    let k = Vec3::splat(0.57735);
    let (s, c) = og_core::math::sin_cos(a);
    rgb * c + k.cross(rgb) * s + k * k.dot(rgb) * (1.0 - c)
}

/// What an effect's colour means and how it covers what lies behind it.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum FxLook {
    /// Light it gives off (fire, sparks, magic, lasers): its colour, times
    /// its coverage, is added to the image, and `opacity` of its coverage
    /// hides what lies behind (0 a pure glow, 1 a solid flame core or a
    /// stylised opaque shape). `exposure_weight` 1 is exposed with the
    /// scene (a fire is brighter at night than a lamp-lit wall);
    /// towards 0 its colour reaches the screen as authored whatever the
    /// exposure (HDRP's exposure weight).
    Emissive { opacity: f32, exposure_weight: f32 },
    /// A medium lit by the scene (smoke, dust, steam, spray): its colour is
    /// the medium's albedo, its coverage hides what lies behind, and it
    /// scatters the light reaching it, the sun's forwards by `phase`
    /// (Henyey-Greenstein's g, -1 to 1).
    Medium { phase: f32 },
    /// Solid pieces lit as surfaces (debris, leaves, shells; mesh particles
    /// only): `roughness` 1 matte, below it glinting; `translucency` the
    /// share of the light on its far side that passes through a thin piece.
    Surface { roughness: f32, translucency: f32 },
    /// Bends the image behind it by up to `strength` of the screen's height
    /// (heat haze, shock rings; billboards only).
    Distortion { strength: f32 },
    /// What lies behind multiplied by its colour (scorch, tinted glass).
    Multiply,
    /// Its colour taken away from what lies behind (a void, ink).
    Subtract,
}

/// How a look blends over the image: the renderer's pipelines differ by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FxBlend {
    /// Premultiplied colour over what lies behind, in depth order.
    Ordered,
    Multiply,
    Subtract,
    /// The image behind drawn shifted.
    Distort,
}

impl FxLook {
    /// The default emissive: a glow that hides nothing, exposed with the scene.
    pub const EMISSIVE: FxLook = FxLook::Emissive {
        opacity: 0.0,
        exposure_weight: 1.0,
    };
    /// The default medium: smoke's forward scattering.
    pub const MEDIUM: FxLook = FxLook::Medium { phase: 0.55 };
    /// The default surface: matte, letting no light through.
    pub const SURFACE: FxLook = FxLook::Surface {
        roughness: 1.0,
        translucency: 0.0,
    };

    pub fn blend(self) -> FxBlend {
        match self {
            FxLook::Emissive { .. } | FxLook::Medium { .. } | FxLook::Surface { .. } => {
                FxBlend::Ordered
            }
            FxLook::Distortion { .. } => FxBlend::Distort,
            FxLook::Multiply => FxBlend::Multiply,
            FxLook::Subtract => FxBlend::Subtract,
        }
    }

    /// The four numbers the renderer's shaders read it by (`FX_*` in
    /// effect.wgsl): x the kind (0 emissive, 1 medium, 2 surface, 3
    /// distortion, 4 multiply, 5 subtract), then its parameters.
    pub fn gpu(self) -> [f32; 4] {
        match self {
            FxLook::Emissive {
                opacity,
                exposure_weight,
            } => [0.0, opacity, exposure_weight, 0.0],
            FxLook::Medium { phase } => [1.0, phase, 0.0, 0.0],
            FxLook::Surface {
                roughness,
                translucency,
            } => [2.0, roughness, translucency, 0.0],
            FxLook::Distortion { strength } => [3.0, strength, 0.0, 0.0],
            FxLook::Multiply => [4.0, 0.0, 0.0, 0.0],
            FxLook::Subtract => [5.0, 0.0, 0.0, 0.0],
        }
    }

    /// Refuses parameters out of range, naming why.
    pub fn validate(self) -> Result<(), String> {
        let unit = |name: &str, v: f32| {
            if v.is_finite() && (0.0..=1.0).contains(&v) {
                Ok(())
            } else {
                Err(format!("look {name} {v} (0 to 1)"))
            }
        };
        match self {
            FxLook::Emissive {
                opacity,
                exposure_weight,
            } => {
                unit("opacity", opacity)?;
                unit("exposureWeight", exposure_weight)
            }
            FxLook::Medium { phase } if !(phase.is_finite() && phase.abs() < 1.0) => {
                Err(format!("look phase {phase} (above -1, below 1)"))
            }
            FxLook::Surface {
                roughness,
                translucency,
            } => {
                unit("roughness", roughness)?;
                unit("translucency", translucency)
            }
            FxLook::Distortion { strength } if !(strength.is_finite() && strength >= 0.0) => {
                Err(format!("look strength {strength}"))
            }
            _ => Ok(()),
        }
    }
}
