//! The sky pass's module.

use og_render_data::shader_source::FRAME_WGSL;

/// The clouds (their shape, the high sheet, their light, their march, the
/// rain and the cloud pass's march and resolve), then the sky and the
/// aurora in it.
pub(crate) const SKY_WGSL: &str = concat!(
    wgsl!("clouds_shape.wgsl"),
    wgsl!("clouds_cirrus.wgsl"),
    wgsl!("clouds_light.wgsl"),
    wgsl!("clouds_march.wgsl"),
    wgsl!("clouds_rain.wgsl"),
    wgsl!("clouds_temporal.wgsl"),
    wgsl!("sky.wgsl"),
    wgsl!("sky_aurora.wgsl")
);
/// The sky pass's module: the frame (with the physical sky), the sky pass.
pub(crate) fn sky_source() -> String {
    format!("{FRAME_WGSL}{SKY_WGSL}")
}

/// The sky pass's module for a grounded ground that takes shadows
/// (sky_ground.wgsl, ground_heights.rs): the sky's, with the shadow lookups.
pub(crate) fn sky_ground_source() -> String {
    format!(
        "{FRAME_WGSL}{}{SKY_WGSL}{}",
        og_render_data::shader_source::LIGHTING_WGSL,
        wgsl!("sky_ground.wgsl")
    )
}
