//! What the water may cost ([`WaterQuality`]), a row per graphics preset
//! (`RenderQuality::water`). Every row draws the same water: a lower one
//! draws its waves, its foam and its disturbance on coarser grids and
//! leaves out the refraction's blur, the caustics and the planar
//! reflection it picks by itself; nothing a scene asks for changes look.
//! A device without compute (the GL tier) draws every row with the
//! fallbacks the systems name (the waves' spectrum transformed on the
//! CPU, the vertices summing the sea's waves themselves, the foam of the
//! moment without its history).

use crate::QualityPreset;

/// What a frame's water costs. See the module documentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterQuality {
    /// The clipmap's cells along a level's edge and its levels (a sea's
    /// and a rectangular lake's surface).
    pub clip_cells: u32,
    pub clip_levels: u32,
    /// The FFT's cascades per wave field and the texels along a
    /// cascade's edge.
    pub fft_cascades: u32,
    pub fft_size: u32,
    /// How many of the cascades, the coarsest first, displace the
    /// vertices (0: they only shade).
    pub fft_displace: u32,
    /// The foam field's levels and the texels along a level's edge.
    pub foam_levels: u32,
    pub foam_size: u32,
    /// The caustics' grid under the nearest body with caustics.
    pub caustics: bool,
    /// The disturbance's grid along its edge (0: none; the contact foam
    /// stays).
    pub disturbance: u32,
    /// The refraction blurs what it shows by the water's depth and its
    /// waves' roughness (a mip chain of the scene behind).
    pub refraction_blur: bool,
    /// With [`crate::WaterReflection::Auto`] the largest calm body in view
    /// takes the planar reflection.
    pub planar_auto: bool,
    /// The planar reflection's resolution, a fraction of the output's.
    pub planar_scale: f32,
    /// The falls' spray particles, a share of their full count (0: the
    /// mist alone).
    pub spray: f32,
    /// Below this projected size of the fall, its curtain and mist carry
    /// the spray (0: simulate individual drops at every distance).
    pub spray_pixels: f32,
}

impl WaterQuality {
    /// The preset's row.
    pub const fn preset(preset: QualityPreset) -> WaterQuality {
        match preset {
            QualityPreset::Low => WaterQuality {
                clip_cells: 64,
                clip_levels: 8,
                fft_cascades: 2,
                fft_size: 64,
                fft_displace: 0,
                foam_levels: 1,
                foam_size: 128,
                caustics: false,
                disturbance: 0,
                refraction_blur: false,
                planar_auto: false,
                planar_scale: 0.5,
                spray: 0.0,
                spray_pixels: 0.0,
            },
            QualityPreset::Medium => WaterQuality {
                clip_cells: 80,
                clip_levels: 9,
                fft_cascades: 3,
                fft_size: 128,
                fft_displace: 1,
                foam_levels: 2,
                foam_size: 256,
                caustics: true,
                disturbance: 128,
                refraction_blur: false,
                planar_auto: false,
                planar_scale: 0.5,
                spray: 0.5,
                spray_pixels: 32.0,
            },
            QualityPreset::High => WaterQuality {
                clip_cells: 128,
                clip_levels: 10,
                fft_cascades: 3,
                fft_size: 256,
                fft_displace: 2,
                foam_levels: 2,
                foam_size: 512,
                caustics: true,
                disturbance: 256,
                refraction_blur: true,
                planar_auto: true,
                planar_scale: 0.75,
                spray: 1.0,
                spray_pixels: 0.0,
            },
        }
    }
}

impl Default for WaterQuality {
    fn default() -> Self {
        WaterQuality::preset(QualityPreset::Medium)
    }
}
