//! What effects spend at each quality ([`crate::RenderQuality::effects`]):
//! their cost is the pixels they cover and the light each pixel takes,
//! never the particles' count (the simulation is a fraction of a
//! millisecond), so the rows trade fill and lighting.

use crate::QualityPreset;

/// One row of the effects' table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FxBudget {
    /// The least share of the view's height one particle of a system spans
    /// for the system to draw at half resolution (`half_res.rs`).
    pub half_res_size: f32,
    /// Every ordered look qualifies for half resolution, also where the
    /// main pass composites blended surfaces in order (the half-resolution
    /// layer then goes over them): otherwise only glows that hide nothing,
    /// or any look where the pass has no order-independent transparency.
    pub half_res_ordered: bool,
    /// A medium is lit through one shadow lookup at its point and the
    /// sky's light alone (`fx_light.wgsl` `medium_light`'s `cheap`),
    /// instead of two lookups across its puff and the probe GI.
    pub cheap_medium: bool,
    /// Distortion draws (a copy of the frame and a pass of its own).
    pub distortion: bool,
}

impl FxBudget {
    pub(crate) fn of(preset: QualityPreset) -> FxBudget {
        match preset {
            QualityPreset::Low => FxBudget {
                half_res_size: 0.02,
                half_res_ordered: true,
                cheap_medium: true,
                distortion: false,
            },
            QualityPreset::Medium => FxBudget {
                half_res_size: 0.04,
                half_res_ordered: false,
                cheap_medium: false,
                distortion: true,
            },
            QualityPreset::High => FxBudget {
                half_res_size: 0.08,
                half_res_ordered: false,
                cheap_medium: false,
                distortion: true,
            },
        }
    }
}
