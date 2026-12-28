//! Shared shader sources and effect layouts.

use super::*;
pub use og_render_data::shader_source::*;
pub use og_render_data::{WEATHER_SURFACE_STUB, assemble};

/// The lit pipelines' effect group (group 2): the effect uniform, the screen
/// AO, the decal atlas and their sampler, with `planar` ([`planar_slot`])
/// the planar reflection material shaders read (planar.wgsl), and the decal
/// records and cells (bindings 5 and 6, `fx.rs`).
pub(crate) fn fx_layout_entries(planar: bool) -> Vec<wgpu::BindGroupLayoutEntry> {
    let mut entries = vec![
        uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
        texture_entry(1, true, wgpu::TextureViewDimension::D2Array),
        tex2d(2),
        sampler_entry(3, wgpu::SamplerBindingType::Filtering),
    ];
    if planar {
        entries.push(tex2d(4));
    }
    entries.extend(crate::decals::decal_layout_entries());
    entries
}

/// Every module the renderer can compile, in each variant it has: with and
/// without the planar reflection in the lit modules' effect group,
/// multisampled or single depth for the occlusion pyramid, the volumetric
/// fog's froxel grid or raymarch.
pub fn shader_sources() -> Vec<ShaderSource> {
    let mut out = Vec::new();
    shaders::mechanism_sources(&mut out);
    let mut add = |label: &str, wgsl: String| out.push(ShaderSource::plain(label, wgsl));
    crate::sprites::shader_sources(&mut add);
    crate::media::shader_sources(&mut add);
    add("pre-skin", crate::mesh::pre_skin::source());
    crate::systems::shader_sources(&mut add);
    drop(add);
    out.push(ShaderSource::with_caps(
        "mesh snow",
        mesh_snow::source(),
        Caps::COMPUTE | Caps::MRT,
    ));
    out.push(ShaderSource::with_caps(
        "mesh snow (pcss)",
        crate::pipeline_features::Features::NONE.compose_lit(mesh_snow::source(), true),
        Caps::COMPUTE | Caps::MRT | Caps::VERTEX_STORAGE,
    ));
    out.push(ShaderSource::plain(
        "mesh snow shadow",
        mesh_snow::shadow_source(),
    ));
    crate::systems::crowd::subgroup_shader_sources(&mut out);
    out.push(ShaderSource::with_caps(
        "particles (vertex storage)",
        crate::particles_gpu::draw_source(
            &crate::particles_gpu::frame_source(&crate::fluid_shared_source(), true),
            None,
        ),
        Caps::VERTEX_STORAGE,
    ));
    out.push(ShaderSource::plain(
        "joins",
        crate::joins::draw_source(false),
    ));
    for (label, source) in [
        ("joins (vertex storage)", crate::joins::draw_source(true)),
        ("join tiles", crate::joins::tiles_source()),
    ] {
        out.push(ShaderSource::with_caps(label, source, Caps::VERTEX_STORAGE));
    }
    crate::systems::cover::vertex_storage_shader_sources(&mut out);
    crate::systems::terrain::vertex_storage_shader_sources(&mut out);
    crate::systems::ui::vertex_storage_shader_sources(&mut out);
    shaders::with_variants(out)
}

/// The shadow pass slot of the weather occlusion map (weather.rs
/// `shelter_views`), after the cascades' and the local lights' tiles'.
pub(crate) const SHELTER_SLOT: usize = CASCADES + og_render_data::clusters::SHADOW_TILES;
/// The shadow pass slot of the grounded ground's height map (ground_heights.rs
/// `ground_view`), after the shelter map's.
pub(crate) const GROUND_SLOT: usize = SHELTER_SLOT + crate::weather::SHELTERS;
/// The shadow pass slot of the sun's far static view (shadow_fit.rs
/// `fit_far`), after the ground's height map's; also its static cache
/// layer (shadow_cache.rs).
pub(crate) const FAR_SLOT: usize = GROUND_SLOT + 1;
/// The shadow pass slot of the map along the wind (weather/shelter.rs `lee`).
pub(crate) const LEE_SLOT: usize = FAR_SLOT + 1;
/// Uniform slots of the shadow passes (dynamic offsets): the cascades, the
/// local lights' tiles, the weather occlusion map, the ground's height
/// map, the far static view, then the map along the wind.
pub(crate) const SHADOW_SLOTS: usize = LEE_SLOT + 1;
/// A shadow pass slot's stride: its uniform rounded up to the dynamic
/// offset alignment.
pub(crate) const SHADOW_SLOT_STRIDE: u64 =
    (std::mem::size_of::<ShadowPassUniform>() as u64).next_multiple_of(256);
