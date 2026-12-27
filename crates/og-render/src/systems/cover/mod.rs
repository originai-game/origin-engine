//! Ground cover: what grows on a terrain by the placement kernel's rules
//! (og-cover), and the cover field every reader of it shares.
//!
//! - [`blades`]: grass blades, and [`scatter`] with [`scatter_cull`]: the
//!   copies of meshes and models and their cards (og-render-data's
//!   `impostor`).
//! - [`budget`]: what the cover may cost (`RenderQuality::vegetation`).
//! - [`place`]: a cover's copies placed by the kernel, a chunk at a time.
//! - [`clear`]: what clears a terrain of its cover: its clearings and its
//!   waters' resting levels.
//! - [`ground`]: a terrain as the kernel reads it (its ground, rasters and
//!   the WGSL host of its texels).
//! - [`field`]: the cover field around the camera (cover_field.wgsl),
//!   [`field_inputs`], the covers it weighs, and [`field_mesh`], a cover's
//!   mesh as it sees it from afar.
//! - [`edits`]: what a terrain's edits in place leave stale of its cover.

pub(crate) mod blades;
pub(crate) mod budget;
pub(crate) mod canopy;
pub(crate) mod clear;
pub(crate) mod edits;
pub(crate) mod field;
pub(crate) mod field_inputs;
pub(crate) mod field_mesh;
pub(crate) use crate::fields::cover_ground as ground;
pub(crate) mod growth;
pub(crate) mod limits;
pub(crate) mod place;
pub(crate) mod scatter;
pub(crate) mod scatter_cull;
pub(crate) mod shade;

/// The lit features the scene's cover asks for (`pipeline_features.rs`):
/// the cover field on the ground, with anything growing.
pub(crate) fn features(scene: &crate::RenderScene) -> crate::pipeline_features::Features {
    use crate::pipeline_features::Features;
    Features::NONE
        .with(
            Features::COVER,
            !scene.world.grass.is_empty() || !scene.world.scatters.is_empty(),
        )
        .with(
            Features::EXPOSE_SOIL,
            scene.world.terrains.iter().any(|t| t.expose_soil),
        )
}

/// The system's modules for [`crate::shader_sources`]: a label and its WGSL.
pub(crate) fn shader_sources(add: &mut dyn FnMut(&str, String)) {
    add("cover growth", growth::source());
    add("cover field", field::update_source());
    add("cover place", place::source());
    add("scatter cull", crate::scatter_cull::source());
    add(
        "scatter",
        crate::scatter_lit_source(&crate::hooks::default_hooks(), false),
    );
    // Built only with Caps::RG32_STORAGE (wgsl_rules.rs `compat`).
    add(
        "scatter (prepass depth) foreground",
        wgsl!("scatter_front.wgsl").into(),
    );
    add(
        "scatter (prepass depth)",
        crate::scatter_lit_source(&crate::hooks::default_hooks(), true),
    );
    add(
        "scatter shadow",
        crate::scatter_shadow_source(&crate::hooks::default_hooks()),
    );
    add("grass", crate::blades::lit_source(false));
    add("grass shadow", crate::blades::shadow_source(false));
    add("grass fill", crate::blades::fill_source(false));
    add("grass show", crate::blades::show_source(false));
    add("grass light", crate::blades::light_source());
}

/// Grass modules compiled only when [`crate::Caps::VERTEX_STORAGE`] is present.
pub(crate) fn vertex_storage_shader_sources(out: &mut Vec<crate::ShaderSource>) {
    let caps = crate::Caps::VERTEX_STORAGE;
    out.push(crate::ShaderSource::with_caps(
        "grass (vertex storage)",
        crate::blades::lit_source(true),
        caps,
    ));
    out.push(crate::ShaderSource::with_caps(
        "grass shadow (vertex storage)",
        crate::blades::shadow_source(true),
        caps,
    ));
    out.push(crate::ShaderSource::with_caps(
        "grass fill (vertex storage)",
        crate::blades::fill_source(true),
        caps,
    ));
    out.push(crate::ShaderSource::with_caps(
        "grass show (vertex storage)",
        crate::blades::show_source(true),
        caps,
    ));
}
