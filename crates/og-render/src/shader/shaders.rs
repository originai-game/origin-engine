//! Every WGSL module the renderer compiles, as text: the list
//! `tests/shaders.rs` validates with naga (and translates for Metal,
//! Vulkan and DX12) in the gate, so a shader error is a failed build and
//! never reaches a player. Each entry is built by the same function or
//! constant the renderer's own call site uses; a new `create_shader_module`
//! site adds its module here. Material shaders a game declares are game
//! content: the cook validates them (`lit_module_source`).

/// One module: a label, its WGSL, the pipeline-overridable constants a
/// pipeline sets on it, and the capabilities the renderer requires before
/// compiling it (so `tests/wgsl_rules.rs` validates `Tier::Full` extensions
/// by capability bit while keeping `Tier::Compat` strictly checked).
#[derive(Clone, Debug)]
pub struct ShaderSource {
    pub label: String,
    pub wgsl: String,
    /// Overrides set for this variant (the rest keep their defaults): the
    /// lean lit pipelines' `DISCARD` false, which drops the fragment discard.
    pub constants: Vec<(String, f64)>,
    /// Capabilities required to compile this module (`Caps::NONE` = runs on
    /// every tier including `Tier::Compat`).
    pub needs: crate::Caps,
}

impl ShaderSource {
    /// A module with no overrides set and no extra capability requirements.
    pub(crate) fn plain(label: &str, wgsl: String) -> ShaderSource {
        ShaderSource {
            label: label.to_string(),
            wgsl,
            constants: Vec::new(),
            needs: crate::Caps::NONE,
        }
    }

    /// A module gated on `needs` (validated under those capabilities rather
    /// than the `Tier::Compat` ceiling).
    pub(crate) fn with_caps(label: &str, wgsl: String, needs: crate::Caps) -> ShaderSource {
        ShaderSource {
            label: label.to_string(),
            wgsl,
            constants: Vec::new(),
            needs,
        }
    }
}

/// The renderer's own modules made without wgpu's loop bounding
/// (`unbounded_shader`), by their label in [`shader_sources`]
/// (their variants too). `tests/shader_loops.rs` proves every loop in them
/// ends.
pub const UNBOUNDED_MODULES: &[&str] = &[
    "stylise",
    "terrain",
    "terrain aged",
    "terrain shadow",
    "volumetric",
    "volumetric raymarch",
];

/// The mechanisms' modules, in each variant they have: with and without
/// the planar reflection in the lit modules' effect group, multisampled
/// or single depth for the occlusion pyramid, the volumetric fog's froxel
/// grid or raymarch. A world system lists its own (`systems/`).
pub(crate) fn mechanism_sources(out: &mut Vec<ShaderSource>) {
    let mut add = |label: &str, wgsl: String| out.push(ShaderSource::plain(label, wgsl));
    let hooks = crate::hooks::default_hooks();
    let interior = crate::hooks::hooks_section(
        &[],
        "fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {
            return vec4<f32>(hook_interior(h, h.uv, vec3<f32>(1.0)).xyz, c.a);
        }",
    );
    add("pbr interior", crate::lit_source_with(&interior, false));
    let ink = crate::hooks::hooks_section(
        &[],
        "fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {
            let brow = sd_bezier2(h.uv, vec2<f32>(0.2), vec2<f32>(0.5, 0.0), vec2<f32>(0.8, 0.2));
            let eye = sd_ellipse2(h.local.xy, vec2<f32>(0.1, 0.2));
            return mix(c, vec4<f32>(0.0), max(ink(brow - 0.02, uv_pixel()), ink(eye, local_pixel())));
        }",
    );
    add("pbr ink", crate::lit_source_with(&ink, false));
    add("physical ink", crate::physical_source(&ink));
    // With two planar reflections (RenderDesc::planar_reflections) the lit
    // module reads the effect group's planar reflection.
    for (planars, planar) in planar_variants() {
        add(
            &format!("pbr{planars}"),
            crate::lit_source_with(&hooks, planar),
        );
        add(
            &format!("pbr array maps{planars}"),
            crate::material::array_lit_source(
                &crate::lit_source_with(&hooks, planar),
                false,
                crate::pipeline_features::Features::NONE,
            ),
        );
    }
    // One a distance function draws (`shape_at`).
    let shape = crate::hooks::hooks_section(
        &[],
        "fn shape_at(h: Hook, p: Params) -> f32 { return sd_sphere(h.local, 0.5) - 0.1 * fbm3(h.local, 2.0, 2, 1u); }",
    );
    add("pbr shape", crate::lit_source_with(&shape, false));
    add("shadow shape", crate::shadow_source(&shape));
    add("physical", crate::physical_source(&hooks));
    add(
        "stochastic histogram",
        crate::shading::stochastic::WGSL.to_string(),
    );
    add("meshlet cull", crate::meshlet_gpu::cull_source());
    add(
        "meshlet compact",
        crate::meshlet_gpu::compact::compact_source(false),
    );
    add(
        "meshlet index list",
        crate::meshlet_gpu::MESHLET_INDEX_WGSL.to_string(),
    );
    add("shadow", crate::shadow_source(&hooks));
    // The vegetation's simulated wind field (G2).
    add("wind field", crate::wind_field::source());
    add("grass trample", crate::trample::source());
    add("meshlet lit", crate::meshlet_gpu::lit_source(false));
    add("meshlet lit (planar)", crate::meshlet_gpu::lit_source(true));
    add("meshlet shadow", crate::meshlet_gpu::shadow_source());
    add("meshlet early depth", crate::meshlet_gpu::depth_source());
    add("meshlet raster", crate::meshlet_gpu::raster_source());
    add(
        "shadow array maps",
        crate::material::array_shadow_source(&crate::shadow_source(&hooks)),
    );
    // A full custom shader (custom.rs), lit and unlit, and its casters.
    let example = crate::custom::example();
    for lit in [true, false] {
        add(
            &format!("custom full lit={lit}"),
            crate::custom::lit_source(&example, lit),
        );
    }
    add("custom full shadow", crate::custom::shadow_source(&example));
    add("view resolve", crate::views::resolve_color_source());
    add("view glow", crate::views::glow_source());
    add(
        "custom post (crt)",
        crate::post_custom::post_module_source(&crate::post_custom::example_crt()),
    );
    // A target's depth texture: from the view's linear depth prepass.
    add("view resolve depth", crate::views::resolve_depth_source());
    add("lines", crate::lines::LINES_WGSL.to_string());
    // The probe GI's trace and blend (gi_probes.rs).
    add("gi probes trace", crate::gi_probes::trace_source());
    add("gi probes blend", crate::gi_probes::blend_source());
    add("gi colours", crate::gi_colors::source());
    // Auto exposure's incident meter (post/incident.rs).
    add(
        "incident meter",
        crate::post::incident::source(false, false),
    );
    add(
        "incident meter depth",
        crate::post::incident::source(true, false),
    );
    add(
        "incident meter msaa",
        crate::post::incident::source(true, true),
    );
    add(
        "incident meter cells",
        crate::post::incident::cells_source(),
    );
    add("pre-exposure", crate::post::pre_exposure::source());
    add("ssr", crate::ssr::source(false));
    add("ribbon", crate::ribbon_source());
    // What the cook runs for a distance function (og-cook's sdf).
    add(
        "shapes",
        [og_render_data::LIBRARY_WGSL, og_render_data::SHAPES_WGSL].concat(),
    );
    add("volumetric", crate::volumetric::source(true));
    // RenderDesc::volumetric's raymarch.
    add("volumetric raymarch", crate::volumetric::source(false));
    // The light grid's reader on its own.
    add(
        "froxel light",
        format!(
            "{}{}",
            crate::FRAME_WGSL,
            crate::froxel_light::FROXEL_LIGHT_WGSL
        ),
    );
    add("cookie", crate::area::cookie_source());
    add("shadow keep", crate::shadow_keep::source());
    add(
        "particles",
        crate::particles_gpu::draw_source(
            &crate::particles_gpu::frame_source(&crate::fluid_shared_source(), false),
            None,
        ),
    );
    add("effect meshes", crate::particles::effect_mesh::source(None));
    // One a hook fills (`medium_at`).
    add(
        "effect meshes (volume)",
        crate::particles::effect_mesh::source(Some(&crate::MaterialShader {
            name: "volume".into(),
            code: "fn medium_at(h: Hook, p: Params) -> Medium { return Medium(h.local.x, h.world, vec3<f32>(h.time)); }".into(),
            params: Vec::new(),
            mode: Default::default(),
        })),
    );
    add(
        "fx upsample",
        crate::particles::half_res::FX_UPSAMPLE_WGSL.to_string(),
    );
    for (label, wgsl) in crate::post::post_sources() {
        add(label, wgsl);
    }
    for (label, wgsl) in crate::post::fsr::sources() {
        add(label, wgsl);
    }
    add("glass", crate::glass::GLASS_WGSL.to_string());
    add(
        "color filter",
        crate::color_vision::COLOR_FILTER_WGSL.to_string(),
    );
    add("mipmap", crate::mips::MIPMAP_WGSL.to_string());
    add(
        "decal atlas",
        crate::decal_atlas::DECAL_ATLAS_WGSL.to_string(),
    );
    add("ibl", crate::ibl::ibl_source());
    add("probe distance", crate::probes::distance::source(false));
    add(
        "probe distance (msaa)",
        crate::probes::distance::source(true),
    );
    add("sky ease", crate::sky_capture::ease_source());
    add("cloud noise", crate::clouds::NOISE_WGSL.to_string());
    add("cloud shadow", crate::clouds::bake_source());
    add(
        "cloud shadow follow",
        crate::clouds::FOLLOW_WGSL.to_string(),
    );
    add("cloud bounds", crate::clouds::BOUNDS_WGSL.to_string());
    add(
        "puff pack",
        crate::particles::puff_depth::PACK_WGSL.to_string(),
    );
    add("trails", crate::ribbons_gpu::WGSL.to_string());
    add("particle sprites", crate::particles_gpu::sprites_source());
    add("pack", crate::physical::PACK_WGSL.to_string());
    add(
        "transmission depth",
        crate::shading::physical::volume::depth_source(false),
    );
    add(
        "transmission depth (msaa)",
        crate::shading::physical::volume::depth_source(true),
    );
    add("video fold", crate::gpu::video::fold_source());
    add("video yuv", crate::gpu::video::yuv_source());
    // Compute: GPU particles and GPU culling.
    add("particle sim", crate::particles_gpu::sim_source());
    add("particle compact", crate::particles_gpu::compact_source());
    add("cull", crate::cull_gpu::cull_source(false));
    add("depth pyramid", crate::cull_gpu::hiz_source());
    add("occluder depth", crate::cull_gpu::DEPTH_WGSL.to_string());
    // Order-independent transparency's resolve (oit.rs), each variant.
    for (msaa, list) in [(false, false), (true, false), (false, true), (true, true)] {
        add(
            &format!("oit resolve (msaa {msaa}, lists {list})"),
            crate::oit::resolve_source(
                msaa,
                list.then_some(crate::oit::DEFAULT_TRANSPARENCY_LAYERS),
            ),
        );
    }
    // The lean lit pipelines' variant of the standard lit module (plain
    // materials, `pbr_lean.wgsl`): `DISCARD` false, no discard.
    for (planars, planar) in planar_variants() {
        out.push(ShaderSource {
            label: format!("pbr lean{planars}"),
            wgsl: crate::lit_source_with(&hooks, planar),
            constants: vec![("DISCARD".to_string(), 0.0)],
            needs: crate::Caps::NONE,
        });
    }
    // The volumetric pass's pipelines under water (volumetric.rs
    // `Medium::Water`): `VOL_WATER` true.
    for (label, froxel) in [("volumetric", true), ("volumetric raymarch", false)] {
        out.push(ShaderSource {
            label: format!("{label} (water)"),
            wgsl: crate::volumetric::source(froxel),
            constants: vec![("VOL_WATER".to_string(), 1.0)],
            needs: crate::Caps::NONE,
        });
    }
    // Visibility-buffer resolve pipelines (meshlet_gpu/vis.rs): analytic
    // derivatives and no alpha-test discard.
    out.push(ShaderSource {
        label: "meshlet resolve".to_string(),
        wgsl: crate::meshlet_gpu::lit_source(false),
        constants: vec![("ANALYTIC".to_string(), 1.0), ("DISCARD".to_string(), 0.0)],
        needs: crate::Caps::VERTEX_STORAGE | crate::Caps::HIGH_BINDING_SLOTS,
    });
    // Tier::Full subgroup (WG=256) and f16 compute shader variants.
    out.push(ShaderSource::with_caps(
        "cull (subgroup)",
        crate::cull_gpu::cull_source(true),
        crate::Caps::SUBGROUP,
    ));
    out.push(ShaderSource::with_caps(
        "meshlet compact (subgroup)",
        crate::meshlet_gpu::compact::compact_source(true),
        crate::Caps::SUBGROUP,
    ));
    out.push(ShaderSource::with_caps(
        "exposure hist (subgroup)",
        crate::post::exposure_hist::source_sg(),
        crate::Caps::SUBGROUP,
    ));
    for (planars, planar) in planar_variants() {
        out.push(ShaderSource {
            label: format!("pbr bindless{planars}"),
            wgsl: crate::bindless::bindless_lit_source(
                &crate::lit_source_with(&hooks, planar),
                true,
                crate::pipeline_features::Features::NONE,
            ),
            constants: vec![("ANALYTIC".to_string(), 1.0), ("DISCARD".to_string(), 0.0)],
            needs: crate::Caps::BINDLESS_TEXTURES | crate::Caps::VERTEX_STORAGE,
        });
    }
    // Tier::Full PCSS blocker-search shadow variants (`ShaderDefines::SHADOW_PCSS`).
    out.push(ShaderSource::with_caps(
        "pbr (pcss)",
        crate::pipeline_features::Features::NONE
            .compose_lit(crate::lit_source_with(&hooks, false), true),
        crate::Caps::VERTEX_STORAGE,
    ));
    out.push(ShaderSource::with_caps(
        "pbr array maps (pcss)",
        crate::material::array_lit_source(
            &crate::lit_source_with(&hooks, false),
            true,
            crate::pipeline_features::Features::NONE,
        ),
        crate::Caps::VERTEX_STORAGE,
    ));
    let every = crate::LitFeatures::NAMED
        .iter()
        .fold(crate::LitFeatures::NONE, |a, (f, _)| a | *f)
        .features();
    out.push(ShaderSource {
        label: "pbr bindless (weather excluded)".into(),
        wgsl: crate::bindless::bindless_lit_source(
            &crate::lit_source_with(&hooks, false),
            false,
            every,
        ),
        constants: vec![("ANALYTIC".to_string(), 1.0), ("DISCARD".to_string(), 0.0)],
        needs: crate::Caps::BINDLESS_TEXTURES | crate::Caps::VERTEX_STORAGE,
    });
    out.push(ShaderSource::with_caps(
        "pbr array maps (weather excluded)",
        crate::material::array_lit_source(&crate::lit_source_with(&hooks, false), false, every),
        crate::Caps::NONE,
    ));
    out.push(ShaderSource::with_caps(
        "ssr (rg32)",
        crate::ssr::source(true),
        crate::Caps::COMPUTE | crate::Caps::RG32_STORAGE,
    ));
    out.push(ShaderSource::with_caps(
        "gi denoise (rg32)",
        crate::post::gi_denoise::source(true),
        crate::Caps::COMPUTE | crate::Caps::RG32_STORAGE,
    ));
}

/// `out` and its modules' variants.
pub(crate) fn with_variants(mut out: Vec<ShaderSource>) -> Vec<ShaderSource> {
    // Each module with lit features, as its variant without any
    // (pipeline_features.rs): the code the overrides fold away must leave a
    // module every backend takes.
    let off: Vec<ShaderSource> = out
        .iter()
        .filter_map(|s| {
            use crate::pipeline_features::Features;
            let declared = Features::declared(&s.wgsl);
            (declared != Features::NONE).then(|| ShaderSource {
                label: format!("{} (features off)", s.label),
                wgsl: s.wgsl.clone(),
                constants: s
                    .constants
                    .iter()
                    .cloned()
                    .chain(
                        Features::NONE
                            .constants(declared)
                            .into_iter()
                            .map(|(k, v)| (k.to_string(), v)),
                    )
                    .collect(),
                needs: s.needs,
            })
        })
        .collect();
    // And as a renderer made without every listed feature makes it
    // (RenderDesc::without): each override false in its text, the
    // weather's stub in the weather's place.
    let every = crate::LitFeatures::NAMED
        .iter()
        .fold(crate::LitFeatures::NONE, |a, (f, _)| a | *f)
        .features();
    let left_out: Vec<ShaderSource> = out
        .iter()
        .filter(|s| {
            crate::pipeline_features::Features::declared(&s.wgsl)
                != crate::pipeline_features::Features::NONE
        })
        .map(|s| ShaderSource {
            label: format!("{} (left out)", s.label),
            wgsl: every.leave_out(s.wgsl.clone()),
            constants: s.constants.clone(),
            needs: s.needs,
        })
        .collect();
    out.extend(off);
    out.extend(left_out);
    out
}

/// The lit module's planar reflection variants: a label suffix and whether
/// the effect group carries the reflection, for each count of
/// [`crate::RenderDesc::planar_reflections`] that differs.
fn planar_variants() -> Vec<(&'static str, bool)> {
    let mut v = vec![("", crate::planar_slot(1))];
    if crate::planar_slot(crate::MAX_PLANAR_REFLECTIONS) {
        v.push((", two planar reflections", true));
    }
    v
}
