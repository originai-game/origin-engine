//! The air and what is in it: fog and the sky's look (`atmosphere`), the
//! physical sky and its air between the eye and the scene (`aerial`), the
//! clouds' march, fog lit as a volume, the aurora, the
//! sky's capture for the image-based light and the weather. Every lit
//! shader reads it through the frame's uniform, so it is a mechanism.

pub(crate) mod aerial;
pub(crate) mod atmosphere;
pub(crate) mod aurora;
pub(crate) mod clouds;
pub(crate) mod sky;
pub(crate) mod sky_capture;
pub(crate) mod sky_lut;
pub(crate) mod sky_physical;
pub(crate) mod volumetric;
pub(crate) mod weather;

/// The sky's and the aurora's modules for [`crate::shader_sources`]: a
/// label and its WGSL.
pub(crate) fn shader_sources(add: &mut dyn FnMut(&str, String)) {
    add("sky", crate::sky_source());
    add("sky ground", crate::sky_ground_source());
    add("sky view lut", sky_lut::source());
    add("aerial volume", aerial::source());
    add("ground open", crate::ground_heights::open_source());
    add(
        "aurora footprint",
        crate::aurora::FOOTPRINT_WGSL.to_string(),
    );
}
