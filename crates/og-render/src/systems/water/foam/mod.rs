//! The foam field. PLACEHOLDER: the foam field's block of the body's
//! uniform (`FoamBlock` in water_foam.wgsl).

/// `FoamBlock` in water_foam.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct FoamGpu {
    pub head: [f32; 4],
}

/// The foam field's own modules for [`crate::shader_sources`] (its compute
/// passes; its parts of the surface's module are in `super::pipelines`).
pub(crate) fn shader_sources(_add: &mut dyn FnMut(&str, String)) {}
