//! What the renderer reads off its adapter before it makes the device: the
//! capability set (the adapter's, less what the caller treats as absent,
//! under the tier's ceiling), antialiasing and samples, the limits and
//! features it asks for, the shadow sizes, and the RenderInfo it reports.

use super::*;

pub(super) struct AdapterPlanInputs<'a> {
    pub adapter: &'a wgpu::Adapter,
    pub desc: &'a RenderDesc,
    pub surface: Option<&'a (wgpu::Surface<'static>, wgpu::SurfaceConfiguration)>,
}

pub(super) struct AdapterPlanOutputs {
    pub adapter_info: wgpu::AdapterInfo,
    pub caps: Caps,
    pub flags: wgpu::DownlevelFlags,
    pub indirect: bool,
    pub antialias: Antialias,
    pub samples: u32,
    pub limits: wgpu::Limits,
    pub shadow_size: u32,
    pub cascades: u32,
    pub cache_dir: Option<std::path::PathBuf>,
    pub crowd_indirect: bool,
    pub info: RenderInfo,
    pub features: wgpu::Features,
}

impl Renderer {
    /// Reads the adapter's capabilities and plans the device the renderer asks for.
    #[allow(clippy::too_many_lines)]
    pub(super) fn adapter_plan(
        AdapterPlanInputs {
            adapter,
            desc,
            surface,
        }: AdapterPlanInputs<'_>,
    ) -> AdapterPlanOutputs {
        let adapter_info = adapter.get_info();
        let software = is_software_adapter(adapter_info.device_type, &adapter_info.name);
        let tier = Tier::for_device(desc.tier, &adapter_info, adapter.features());
        // What the adapter has, less what the caller treats as absent,
        // under the tier's ceiling (caps.rs): every decision below about
        // the device reads these.
        let adapter_features = adapter.features() - desc.without_features;
        let adapter_flags = adapter.get_downlevel_capabilities().flags - desc.without_downlevel;
        let per_stage = adapter.limits();
        let rg32_usages = adapter
            .get_texture_format_features(wgpu::TextureFormat::Rg32Float)
            .allowed_usages;
        // Request extended limits on Tier::Full (capped at safe ceilings so
        // drivers never fail device creation), while constrained tiers stay
        // at downlevel/compatibility defaults.
        let mut limits = wgpu::Limits::downlevel_defaults().using_resolution(per_stage.clone());
        if tier == Tier::Full {
            limits.max_sampled_textures_per_shader_stage = limits
                .max_sampled_textures_per_shader_stage
                .max(32)
                .min(per_stage.max_sampled_textures_per_shader_stage);
            limits.max_storage_buffers_per_shader_stage = limits
                .max_storage_buffers_per_shader_stage
                .max(16)
                .min(per_stage.max_storage_buffers_per_shader_stage);
            limits.max_storage_buffer_binding_size = limits
                .max_storage_buffer_binding_size
                .max(512 * 1024 * 1024)
                .min(per_stage.max_storage_buffer_binding_size);
            limits.max_buffer_size = limits
                .max_buffer_size
                .max(1024 * 1024 * 1024)
                .min(per_stage.max_buffer_size);
            limits.max_color_attachments = limits
                .max_color_attachments
                .max(8)
                .min(per_stage.max_color_attachments);
            limits.max_texture_array_layers = limits
                .max_texture_array_layers
                .max(2048)
                .min(per_stage.max_texture_array_layers);
            limits.max_uniform_buffer_binding_size = limits
                .max_uniform_buffer_binding_size
                .max(65536)
                .min(per_stage.max_uniform_buffer_binding_size);
            limits.max_compute_invocations_per_workgroup = limits
                .max_compute_invocations_per_workgroup
                .max(256)
                .min(per_stage.max_compute_invocations_per_workgroup);
            limits.max_compute_workgroup_size_x = limits
                .max_compute_workgroup_size_x
                .max(256)
                .min(per_stage.max_compute_workgroup_size_x);
            limits.max_compute_workgroup_size_y = limits
                .max_compute_workgroup_size_y
                .max(256)
                .min(per_stage.max_compute_workgroup_size_y);
            limits.max_binding_array_elements_per_shader_stage =
                crate::bindless::MAX_BINDLESS_TEXTURES
                    .min(per_stage.max_binding_array_elements_per_shader_stage);
        } else {
            // Compute and storage buffers at downlevel defaults' counts, with
            // WebGPU's eight storage buffers a stage (og.motion's kernels bind
            // up to seven).
            limits.max_storage_buffers_per_shader_stage = limits
                .max_storage_buffers_per_shader_stage
                .max(8)
                .min(per_stage.max_storage_buffers_per_shader_stage);
        }
        // The same counts in the vertex and fragment stages, under what the
        // adapter has there: a core device sets them from the per-stage ones
        // itself, while a compatibility device keeps what is asked for (its
        // defaults allow none in the vertex stage, and UI paint reads five).
        limits.max_storage_buffers_in_vertex_stage = limits
            .max_storage_buffers_per_shader_stage
            .min(per_stage.max_storage_buffers_in_vertex_stage);
        limits.max_storage_buffers_in_fragment_stage = limits
            .max_storage_buffers_per_shader_stage
            .min(per_stage.max_storage_buffers_in_fragment_stage);
        limits.max_storage_textures_in_vertex_stage = limits
            .max_storage_textures_per_shader_stage
            .min(per_stage.max_storage_textures_in_vertex_stage);
        limits.max_storage_textures_in_fragment_stage = limits
            .max_storage_textures_per_shader_stage
            .min(per_stage.max_storage_textures_in_fragment_stage);
        // WebGPU core's 16 inter-stage variables where the adapter has them
        // (the downlevel defaults ask for 15): the linked lists' effect
        // fragments read 14 and the sample mask and facing beside them
        // (oit.rs `supports_lists`).
        limits.max_inter_stage_shader_variables = limits
            .max_inter_stage_shader_variables
            .max(16)
            .min(per_stage.max_inter_stage_shader_variables);
        let limits = tier.compat_limits(limits);

        let rg11b10_usages = adapter
            .get_texture_format_features(wgpu::TextureFormat::Rg11b10Ufloat)
            .allowed_usages;
        let mut caps = Caps::of(adapter_features, adapter_flags, &limits);
        if !rg32_usages.contains(wgpu::TextureUsages::STORAGE_BINDING) {
            caps = caps.without(Caps::RG32_STORAGE);
        }
        if !rg32_usages.contains(wgpu::TextureUsages::RENDER_ATTACHMENT) {
            caps = caps.without(Caps::RG32_RENDERABLE);
        }
        if !rg11b10_usages
            .contains(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING)
        {
            caps = caps.without(Caps::RG11B10_RENDERABLE);
        }
        let caps = caps & tier.ceiling();
        let mut caps = if software { software_caps(caps) } else { caps };
        // The terrain's pass writes textures there (no storage in the vertex
        // stage): without them the ground is drawn flat.
        if software
            && !terrain::WRITTEN_FORMATS.into_iter().all(|f| {
                (adapter.get_texture_format_features(f).allowed_usages)
                    .contains(wgpu::TextureUsages::STORAGE_BINDING)
            })
        {
            caps = caps.without(Caps::TERRAIN_COMPUTE);
        }
        let adapter_features = caps.features(adapter_features);
        let flags = caps.downlevel(adapter_flags);
        // GPU culling and the meshlet path: compute dispatches and indirect draws.
        let indirect = caps.contains(Caps::INDIRECT | Caps::COMPUTE);
        // Compatibility mode multisamples no rgba16float target (the HDR
        // target, gpuweb's compatibility-mode proposal §22).
        let msaa_ok = supports_msaa(adapter) && tier != Tier::Compat && !software;
        let requested_aa = if software {
            software_antialias(desc.antialias)
        } else {
            desc.antialias
        };
        let antialias = match requested_aa {
            Antialias::Off => Antialias::Off,
            Antialias::Taa => Antialias::Taa,
            Antialias::Fxaa => Antialias::Fxaa,
            Antialias::Smaa => Antialias::Smaa,
            Antialias::SmaaT2x => Antialias::SmaaT2x,
            Antialias::Tier => Antialias::Taa,
            Antialias::Msaa4 if msaa_ok => Antialias::Msaa4,
            // No multisampled HDR target: the post-process instead.
            Antialias::Msaa4 => Antialias::Fxaa,
        };
        let samples = if antialias == Antialias::Msaa4 {
            MSAA_SAMPLES
        } else {
            1
        };
        let shadow_size = desc
            .shadow_map_size
            .clamp(64, limits.max_texture_dimension_2d.max(64));
        let shadow_size = if software {
            shadow_size.min(SOFTWARE_SHADOW_SIZE)
        } else {
            shadow_size
        };
        let cascades = desc.shadow_cascades.clamp(1, MAX_CASCADES);
        let cascades = if software {
            cascades.min(SOFTWARE_SHADOW_CASCADES)
        } else {
            cascades
        };
        use crate::texture::TextureFormatsChoice;
        let (mut features, texture_formats) =
            TextureFormats::choose(adapter_features, desc.texture_compression);
        let cache_dir = pipeline_cache::dir();
        if cache_dir.is_some() && adapter_features.contains(wgpu::Features::PIPELINE_CACHE) {
            features |= wgpu::Features::PIPELINE_CACHE;
        }
        // GPU pass timing (`timing.rs`) where the adapter has timestamps
        // (a publish build has none), and og.motion's slice timing when
        // asked (`RenderDesc::timestamps`), publish too.
        if (cfg!(not(feature = "publish")) || desc.timestamps) && caps.contains(Caps::TIMESTAMPS) {
            features |= wgpu::Features::TIMESTAMP_QUERY;
        }
        // Crowds on the GPU-driven path (crowd_gpu.rs) start each level's
        // indirect draw at the first instance the cull found; without the
        // feature they are drawn through the CPU's skinned lists.
        let crowd_indirect =
            caps.contains(Caps::COMPUTE | Caps::INDIRECT | Caps::INDIRECT_FIRST_INSTANCE);
        if crowd_indirect {
            features |= wgpu::Features::INDIRECT_FIRST_INSTANCE;
        }
        for (cap, feat) in [
            (
                Caps::RG11B10_RENDERABLE,
                wgpu::Features::RG11B10UFLOAT_RENDERABLE,
            ),
            (Caps::DEPTH_CLIP_CONTROL, wgpu::Features::DEPTH_CLIP_CONTROL),
            (Caps::SHADER_F16, wgpu::Features::SHADER_F16),
            (Caps::SUBGROUP, wgpu::Features::SUBGROUP),
            (
                Caps::MULTI_DRAW_INDIRECT_COUNT,
                wgpu::Features::MULTI_DRAW_INDIRECT_COUNT,
            ),
            (
                Caps::BINDLESS_TEXTURES,
                wgpu::Features::TEXTURE_BINDING_ARRAY
                    | wgpu::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING
                    | wgpu::Features::PARTIALLY_BOUND_BINDING_ARRAY,
            ),
        ] {
            if caps.contains(cap) {
                features |= feat;
            }
        }
        let mut info = RenderInfo {
            adapter: adapter_info.name.clone(),
            backend: adapter_info.backend,
            device_type: adapter_info.device_type,
            hdr_supported: surface.is_some_and(|(s, _)| {
                display::choose(&s.get_capabilities(adapter), DisplayOutput::Best, None)
                    .is_some_and(|(_, space)| space.is_hdr())
            }),
            hdr: surface.is_some_and(|(_, c)| c.color_space.is_hdr()),
            wide_gamut: surface.is_some_and(|(_, c)| display::wide(c.color_space)),
            antialias,
            msaa_samples: samples,
            shadow_map_size: shadow_size,
            shadow_cascades: cascades,
            shadowed_lights: if software {
                SOFTWARE_SHADOWED_LIGHTS
            } else {
                MAX_SHADOWED_LIGHTS as u32
            },
            texture_formats,
            pipeline_cache: false,
            max_texture_size: limits.max_texture_dimension_2d,
            // The froxel grid is a compute pass: the raymarch without one.
            volumetric: match desc.volumetric {
                _ if !caps.contains(Caps::COMPUTE) => VolumetricMethod::Raymarch,
                v => v.unwrap_or(VolumetricMethod::Froxel),
            },
            volumetric_lights: 0,
            sprite_anisotropy: if flags.contains(wgpu::DownlevelFlags::ANISOTROPIC_FILTERING)
                && !software
            {
                SPRITE_ANISOTROPY
            } else {
                1
            },
            planar_reflections: if software {
                1
            } else {
                desc.planar_reflections.clamp(1, MAX_PLANAR_REFLECTIONS)
            },
            without: desc.without,
            transparency: Transparency::Weighted,
            gpu_crowds: crowd_indirect,
            visual_simulation: caps.contains(Caps::COMPUTE),
            indirect_per_draw: desc.indirect_per_draw || webkit(),
            caps,
            adapter_features: adapter.features(),
            tier,
            reflection_probes: if software {
                reflection_atlas::layer_cap(Tier::Gl)
            } else {
                reflection_atlas::layer_cap(tier)
            },
        };
        info.volumetric_lights = volumetric::lights(info.volumetric);
        log::info!(
            "og-render: {} ({:?}, {:?}, antialias {:?}, shadows {}x{}², textures {:?}/{:?})",
            info.adapter,
            info.backend,
            info.device_type,
            info.antialias,
            cascades,
            shadow_size,
            info.texture_formats.color,
            info.texture_formats.normal
        );
        AdapterPlanOutputs {
            adapter_info,
            caps,
            flags,
            indirect,
            antialias,
            samples,
            limits,
            shadow_size,
            cascades,
            cache_dir,
            crowd_indirect,
            info,
            features,
        }
    }
}
