//! Vegetation: grass, scattered copies, impostors and trample.

pub(crate) mod grass;
pub(crate) mod impostor;
pub(crate) mod scatter;
pub(crate) mod scatter_cull;

/// The system's modules for [`crate::shader_sources`]: a label and its WGSL.
pub(crate) fn shader_sources(add: &mut dyn FnMut(&str, String)) {
    add("scatter cull", crate::scatter_cull::source());
    add(
        "scatter",
        crate::scatter_lit_source(&crate::hooks::default_hooks(), false),
    );
    // Built only with Caps::RG32_STORAGE (wgsl_rules.rs `compat`).
    add(
        "scatter (prepass depth)",
        crate::scatter_lit_source(&crate::hooks::default_hooks(), true),
    );
    add("scatter shadow", crate::scatter_shadow_source());
    add("grass", crate::grass::lit_source(false));
    add("grass shadow", crate::grass::shadow_source(false));
    add("grass fill", crate::grass::fill_source(false));
    add("grass args", crate::grass::args_source());
}

/// Grass modules compiled only when [`crate::Caps::VERTEX_STORAGE`] is present.
pub(crate) fn vertex_storage_shader_sources(out: &mut Vec<crate::ShaderSource>) {
    let caps = crate::Caps::VERTEX_STORAGE;
    out.push(crate::ShaderSource::with_caps(
        "grass (vertex storage)",
        crate::grass::lit_source(true),
        caps,
    ));
    out.push(crate::ShaderSource::with_caps(
        "grass shadow (vertex storage)",
        crate::grass::shadow_source(true),
        caps,
    ));
    out.push(crate::ShaderSource::with_caps(
        "grass fill (vertex storage)",
        crate::grass::fill_source(true),
        caps,
    ));
}
