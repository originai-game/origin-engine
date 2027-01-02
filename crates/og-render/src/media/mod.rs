//! The air and what is in it: fog (`atmosphere`), the sky, its sun and moon
//! (`sky_model`), the physical sky's air and its air between the eye and
//! the scene (`sky_physical`, `aerial`), the
//! clouds' march, fog lit as a volume and the light in its froxels, the aurora, the
//! sky's capture for the image-based light and the weather. Every lit
//! shader reads it through the frame's uniform, so it is a mechanism.

pub(crate) mod aerial;
pub(crate) mod atmosphere;
pub(crate) mod aurora;
pub(crate) mod clouds;
pub(crate) mod froxel_light;
pub(crate) mod roof;
pub(crate) mod sky;
pub(crate) mod sky_capture;
pub(crate) mod sky_clear;
pub(crate) mod sky_lut;
pub(crate) mod sky_model;
pub(crate) mod sky_physical;
pub(crate) mod volumetric;
pub(crate) mod weather;

/// The sky's modules (the aurora's among them) for [`crate::shader_sources`]: a
/// label and its WGSL.
pub(crate) fn shader_sources(add: &mut dyn FnMut(&str, String)) {
    add("sky", crate::sky_source());
    add("sky ground", crate::sky_ground_source());
    add("sky view lut", sky_lut::source());
    add("aerial volume", aerial::source());
    add("air under a roof", roof::source());
    add("ground open", crate::ground_heights::open_source());
}
