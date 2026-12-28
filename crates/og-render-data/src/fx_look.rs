//! How an effect draws ([`FxLook`]): particles, effect materials, effect
//! meshes, trails, beams and ribbons share it.
//!
//! The ordered looks (emissive, medium, surface) are premultiplied: each
//! fragment gives the light it sends to the eye (`rgb`, already times its
//! coverage) and the share of what lies behind it hides (`a`). They are
//! composited in depth order with every other blended surface (the main
//! camera's order-independent pass), so smoke in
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
    /// stylised opaque shape). At `exposure_weight` 0 it is as bright
    /// whatever auto exposure makes of the scene, so a fire looks alike by
    /// day and at night; at 1 its colour is a radiance of the scene's, which
    /// a night's exposure multiplies by thousands (HDRP's exposure weight).
    Emissive { opacity: f32, exposure_weight: f32 },
    /// A medium lit by the scene (smoke, dust, steam, spray): its colour is
    /// the medium's albedo, its coverage hides what lies behind, and it
    /// scatters the light reaching it, the sun's forwards by `phase`
    /// (Henyey-Greenstein's g, -1 to 1). `thick` (0 to 1) is how far each
    /// puff is lit as a piece of one thick cloud, which gives back light
    /// scattered many times, however little it covers alone (0: by its own
    /// coverage). `torn` (0 to 1) is how finely and how hard turbulence
    /// tears a puff without a texture: 0 a billow, 1 shreds.
    Medium { phase: f32, thick: f32, torn: f32 },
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
    /// The default emissive: a glow that hides nothing, alike by day and at night.
    pub const EMISSIVE: FxLook = FxLook::Emissive {
        opacity: 0.0,
        exposure_weight: 0.0,
    };
    /// [`Self::EMISSIVE`]'s colour hiding what lies behind it.
    pub const SOLID: FxLook = FxLook::Emissive {
        opacity: 1.0,
        exposure_weight: 0.0,
    };
    /// The default medium: smoke's forward scattering.
    pub const MEDIUM: FxLook = FxLook::Medium {
        phase: 0.55,
        thick: 0.0,
        torn: 0.0,
    };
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
            FxLook::Medium { phase, thick, torn } => [1.0, phase, thick, torn],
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
            FxLook::Medium { phase, .. } if !(phase.is_finite() && phase.abs() < 1.0) => {
                Err(format!("look phase {phase} (above -1, below 1)"))
            }
            FxLook::Medium { thick, torn, .. } => {
                unit("thick", thick)?;
                unit("torn", torn)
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

/// Active Look and Mood colour context used to resolve [`ColorSource`] into
/// concrete linear RGBA values at cook or extraction time.
#[derive(Clone, Debug, PartialEq)]
pub struct LookColorContext {
    /// Active Look's canonical outline colour (linear RGB).
    pub outline_color: [f32; 3],
    /// Indexed accent colours from the active Look's `ArtPalette` (linear RGB).
    pub accents: Vec<[f32; 3]>,
    /// Active Mood grading tint (linear RGB, `[1, 1, 1]` = neutral).
    pub mood_tint: [f32; 3],
}

impl Default for LookColorContext {
    fn default() -> Self {
        Self {
            outline_color: [0.02, 0.02, 0.03],
            accents: vec![[1.0, 1.0, 1.0]],
            mood_tint: [1.0, 1.0, 1.0],
        }
    }
}

impl LookColorContext {
    /// Canonical linear tint associated with each of the engine's six base moods.
    pub fn mood_tint_for(mood: &str) -> [f32; 3] {
        match mood {
            "bright" => [1.05, 1.03, 0.98],
            "dark" => [0.68, 0.72, 0.84],
            "warm" => [1.12, 0.96, 0.78],
            "cold" => [0.80, 0.92, 1.12],
            "soft" => [0.96, 0.95, 0.94],
            "high-contrast" => [1.08, 1.04, 1.02],
            _ => [1.0, 1.0, 1.0],
        }
    }

    /// Builds a context from an active mood name, linear outline RGB and palette accents.
    pub fn from_mood(mood: &str, outline_color: [f32; 3], accents: Vec<[f32; 3]>) -> Self {
        Self {
            outline_color,
            accents,
            mood_tint: Self::mood_tint_for(mood),
        }
    }

    /// Returns the active outline colour encoded as `#rrggbb` sRGB hex (for `file.vfx2d`).
    pub fn outline_srgb_hex(&self) -> String {
        let to_byte = |lin: f32| -> u8 {
            let c = lin.clamp(0.0, 1.0);
            let s = if c <= 0.0031308 {
                12.92 * c
            } else {
                1.055 * og_core::math::pow(c, 1.0 / 2.4) - 0.055
            };
            (s.clamp(0.0, 1.0) * 255.0).round() as u8
        };
        format!(
            "#{:02x}{:02x}{:02x}",
            to_byte(self.outline_color[0]),
            to_byte(self.outline_color[1]),
            to_byte(self.outline_color[2]),
        )
    }
}

/// Semantic VFX colour source supporting either explicit linear RGBA literals
/// or inheritance from the active Look and Mood palette.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ColorSource {
    /// Explicit linear RGBA literal.
    Literal { rgba: [f32; 4] },
    /// Inherits the active Look's canonical `outlineColor`.
    LookOutline { alpha: f32 },
    /// Inherits an indexed accent slot from the active Look's `ArtPalette` (`0..N`).
    LookAccent { index: u8, alpha: f32 },
    /// Blends a linear base colour toward the active Mood's grading tint.
    MoodTinted {
        base: [f32; 4],
        #[serde(rename = "moodWeight")]
        mood_weight: f32,
    },
}

impl Default for ColorSource {
    fn default() -> Self {
        Self::Literal { rgba: [1.0; 4] }
    }
}

impl From<[f32; 4]> for ColorSource {
    fn from(rgba: [f32; 4]) -> Self {
        Self::Literal { rgba }
    }
}

impl ColorSource {
    /// Constructs an explicit linear RGBA colour source.
    pub const fn literal(rgba: [f32; 4]) -> Self {
        Self::Literal { rgba }
    }

    /// Resolves this semantic colour source against the active Look / Mood context.
    pub fn resolve(&self, ctx: &LookColorContext) -> [f32; 4] {
        match *self {
            Self::Literal { rgba } => rgba,
            Self::LookOutline { alpha } => [
                ctx.outline_color[0],
                ctx.outline_color[1],
                ctx.outline_color[2],
                alpha,
            ],
            Self::LookAccent { index, alpha } => {
                let rgb = if ctx.accents.is_empty() {
                    [1.0, 1.0, 1.0]
                } else {
                    ctx.accents[usize::from(index) % ctx.accents.len()]
                };
                [rgb[0], rgb[1], rgb[2], alpha]
            }
            Self::MoodTinted { base, mood_weight } => {
                let w = mood_weight.clamp(0.0, 1.0);
                let tinted = [
                    base[0] * (1.0 - w + w * ctx.mood_tint[0]),
                    base[1] * (1.0 - w + w * ctx.mood_tint[1]),
                    base[2] * (1.0 - w + w * ctx.mood_tint[2]),
                ];
                [tinted[0], tinted[1], tinted[2], base[3]]
            }
        }
    }

    /// Resolves RGB channels only (for light or emissive fields).
    pub fn resolve_rgb(&self, ctx: &LookColorContext) -> [f32; 3] {
        let [r, g, b, _] = self.resolve(ctx);
        [r, g, b]
    }

    /// Refuses non-finite or out-of-range fields, naming why.
    pub fn validate(&self) -> Result<(), String> {
        match *self {
            Self::Literal { rgba } if !rgba.iter().all(|c| c.is_finite()) => {
                Err("colorSource literal has non-finite channels".into())
            }
            Self::LookOutline { alpha } if !(alpha.is_finite() && (0.0..=1.0).contains(&alpha)) => {
                Err(format!("colorSource lookOutline alpha {alpha} (0 to 1)"))
            }
            Self::LookAccent { alpha, .. }
                if !(alpha.is_finite() && (0.0..=1.0).contains(&alpha)) =>
            {
                Err(format!("colorSource lookAccent alpha {alpha} (0 to 1)"))
            }
            Self::MoodTinted { base, mood_weight } => {
                if !base.iter().all(|c| c.is_finite()) {
                    return Err("colorSource moodTinted base has non-finite channels".into());
                }
                if !(mood_weight.is_finite() && (0.0..=1.0).contains(&mood_weight)) {
                    return Err(format!(
                        "colorSource moodTinted moodWeight {mood_weight} (0 to 1)"
                    ));
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_source_resolves_look_and_mood() {
        let ctx = LookColorContext::from_mood(
            "warm",
            [0.023, 0.011, 0.005],
            vec![[0.9, 0.2, 0.1], [0.1, 0.6, 0.9]],
        );

        assert_eq!(
            ColorSource::LookOutline { alpha: 0.9 }.resolve(&ctx),
            [0.023, 0.011, 0.005, 0.9]
        );
        assert_eq!(
            ColorSource::LookAccent {
                index: 1,
                alpha: 1.0
            }
            .resolve(&ctx),
            [0.1, 0.6, 0.9, 1.0]
        );
        // Out-of-range accent wraps deterministically.
        assert_eq!(
            ColorSource::LookAccent {
                index: 2,
                alpha: 0.5
            }
            .resolve(&ctx),
            [0.9, 0.2, 0.1, 0.5]
        );

        let tinted = ColorSource::MoodTinted {
            base: [1.0, 1.0, 1.0, 0.8],
            mood_weight: 0.5,
        }
        .resolve(&ctx);
        assert!((tinted[0] - 1.06).abs() < 1e-5);
        assert!((tinted[2] - 0.89).abs() < 1e-5);
        assert_eq!(tinted[3], 0.8);

        let encoded = serde_json::to_string(&ColorSource::LookOutline { alpha: 1.0 }).unwrap();
        let decoded: ColorSource = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, ColorSource::LookOutline { alpha: 1.0 });
    }
}
