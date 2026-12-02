//! The bodies' shader (water_surface.wgsl and its parts) and pipelines.

/// The surface's module: the frame group, the light tables, the lighting,
/// the light volumes' hook, the area lights and the shared shading (the
/// surface gathers the light around it and takes the local lights as every
/// lit surface; its body, reflection, highlight and foam are its own),
/// with the rain's part (its rings ring the water as they ring a puddle),
/// then the wave composer's, the foam field's and the water's own parts.
/// It reads no screen occlusion. Without the features in `off` (a renderer
/// made without them).
pub(crate) fn surface_source(off: crate::pipeline_features::Features) -> String {
    off.leave_out(crate::assemble(
        &[
            crate::FRAME_WGSL,
            &crate::Shading::lit().rain().text(),
            &surface_parts(),
        ],
        &[crate::Capability::ScreenAo],
    ))
}

/// The water's own parts, after the shared shading.
fn surface_parts() -> String {
    [
        wgsl!("water_waves.wgsl"),
        wgsl!("water_foam.wgsl"),
        wgsl!("water_optics.wgsl"),
        wgsl!("water_reflect.wgsl"),
        wgsl!("water_glitter.wgsl"),
        wgsl!("water_window.wgsl"),
        wgsl!("water_surface.wgsl"),
        wgsl!("water_curtain.wgsl"),
        wgsl!("water_mist.wgsl"),
    ]
    .concat()
}
