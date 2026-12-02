//! Ground cover: what grows on a terrain by the placement kernel's rules
//! (og-cover), and the cover field every reader of it shares.
//!
//! - [`budget`]: what the cover may cost (`RenderQuality::vegetation`).
//! - [`place`]: a cover's copies placed by the kernel, a chunk at a time.
//! - [`ground`]: a terrain as the kernel reads it (its ground, rasters and
//!   the WGSL host of its texels).
//! - [`field`]: the cover field around the camera (cover_field.wgsl), and
//!   [`field_inputs`], the covers it weighs.

pub(crate) mod budget;
pub(crate) mod field;
pub(crate) mod field_inputs;
pub(crate) mod ground;
pub(crate) mod place;

/// The lit features the scene's cover asks for (`pipeline_features.rs`):
/// the cover field on the ground, with anything growing.
pub(crate) fn features(scene: &crate::RenderScene) -> crate::pipeline_features::Features {
    use crate::pipeline_features::Features;
    Features::NONE.with(
        Features::COVER,
        !scene.world.grass.is_empty() || !scene.world.scatters.is_empty(),
    )
}

/// The system's modules for [`crate::shader_sources`]: a label and its WGSL.
pub(crate) fn shader_sources(add: &mut dyn FnMut(&str, String)) {
    add("cover field", field::update_source());
    add("cover place", place::source());
}
