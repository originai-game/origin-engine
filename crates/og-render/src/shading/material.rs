use glam::{Vec2, Vec3};
pub use og_render_data::material::*;

/// `struct MaterialFactors` in pbr.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct MaterialUniform {
    /// rgb: colour, a: opacity.
    pub base_color: [f32; 4],
    /// x: metalness, y: roughness, zw: normal scale.
    pub mr: [f32; 4],
    /// rgb: emissive x intensity, w: alpha cutoff (< 0: none).
    pub emissive: [f32; 4],
    /// x: normal map (0 none, 1 RGB, 2 two-channel), y: ao intensity (< 0: no
    /// map), z: environment intensity, w: mode bits (1 flat, 2 unlit, 4
    /// blended, 8 unstyled: no shadow tint or outline distance, 16 alpha to
    /// coverage, 32 single-sided: a closed surface, whose sun shadows
    /// compare past its own depth, lighting.wgsl `shadow_closed`; 64, 128,
    /// 256, 512 a base colour, metalness, roughness, emissive map; 1024
    /// metalness and roughness from one texture, read once; 2048 an
    /// alpha-hashed shadow, [`casts_hashed`]; 4096 a solid transmissive
    /// body, whose curved faces bend the light out of its shadow,
    /// material.wgsl `material_shadow_coverage`; 8192 a map drawn anew each
    /// frame, a video or a view: `Renderer::material_bind_group`).
    pub flags: [f32; 4],
    /// x: toon (0 off, 1 gradient map, 2 built-in bands), y: rim intensity,
    /// z: rim power, w: flash amount.
    pub toon: [f32; 4],
    /// rgb: rim colour, w: dissolve amount.
    pub rim: [f32; 4],
    /// rgb: flash colour, w: dissolve edge width.
    pub flash: [f32; 4],
    /// rgb: dissolve edge colour, w: noise scale (negative: the dissolve map).
    pub dissolve: [f32; 4],
    /// x: the row of its line's colour (`post/line_colors.rs`, set with the
    /// material's index), w: outline width in pixels.
    pub outline: [f32; 4],
    /// x: clearcoat, y: clearcoat roughness, z: leaf translucency, w: optical depth scale.
    pub coat: [f32; 4],
    /// rgb: ground dirt colour; w: ground dirt amount.
    pub grime: [f32; 4],
    /// x: grime fade height (m), y: dry stains and twice the 64ths of the
    /// scuffs, z: stochastic tiling, w:
    /// the share of the light a transmissive material's shadow lets
    /// through past its faces' reflection (its transmission; 0 for any
    /// other).
    pub variation: [f32; 4],
    /// Each slot's uv transform ([`StandardMaterial::uv_transforms`]'s
    /// order) as two rows: `[a, b, c, d]` (`u' = a u + b v`, `v' = c u +
    /// d v`) and `[tx, ty, 0, 0]`. Array materials use the base-map
    /// translation row's spare zw for their base/normal array layers;
    /// `uv[3].z` (the metalness slot's spare) holds `paintDetail`, `uv[3].w`
    /// `weathering` and twice the 64ths of `snow`, `uv[5].zw` (the normal slot's) `minWidth` and `detailRepeat`,
    /// `uv[7].zw` (the emissive slot's) `seamWidth` and `seamStrength`,
    /// `uv[9].zw` (the occlusion slot's) [`StandardMaterial::relief`].
    pub uv: [[f32; 4]; 10],
    /// A material shader's parameters (`hooks.rs`).
    pub custom: [[f32; 4]; crate::MAX_SHADER_PARAMS],
    /// The parameters the frames before `stamp`'s drew, for vertex motion
    /// vectors in that frame.
    pub previous_custom: [[f32; 4]; crate::MAX_SHADER_PARAMS],
    /// x: the drawn frame the material was last written in (`FrameUniform::drawn`):
    /// `previous_shader_params()` reads `previous_custom` in that frame
    /// only (frame.wgsl `params_moved`). y: `heightRepeat`, an f32's bits (a
    /// material with a shader has no relief). z: `carPaint`, the same way. w
    /// unused.
    pub stamp: [u32; 4],
}

/// The tail of a [`MaterialUniform`] a shader parameter change writes in
/// one call (engine s98, s100): the new parameters, the ones the frames
/// before drew and the frame they change in. Nothing needs writing on the
/// frames after, paused or not: their number is not the stamp.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct ParamsChange {
    pub custom: [[f32; 4]; crate::MAX_SHADER_PARAMS],
    pub previous_custom: [[f32; 4]; crate::MAX_SHADER_PARAMS],
    pub stamp: [u32; 4],
}

// `previous_custom` directly follows `custom`, and `stamp` it, at the end
// of the uniform: a [`ParamsChange`] written at `custom`'s offset.
const _: () = assert!(
    std::mem::offset_of!(MaterialUniform, previous_custom)
        == std::mem::offset_of!(MaterialUniform, custom)
            + std::mem::size_of::<[[f32; 4]; crate::MAX_SHADER_PARAMS]>()
        && std::mem::offset_of!(MaterialUniform, stamp)
            == std::mem::offset_of!(MaterialUniform, previous_custom)
                + std::mem::size_of::<[[f32; 4]; crate::MAX_SHADER_PARAMS]>()
        && std::mem::size_of::<MaterialUniform>()
            == std::mem::offset_of!(MaterialUniform, custom) + std::mem::size_of::<ParamsChange>()
);

/// `m` with the scene's [`crate::MaterialStyle`] filled into every stylised
/// field the material leaves at its own default: toon and the ramp, the
/// rim light, the outline, flat facets. An unlit material keeps its look,
/// and so does one with `styled` 0 (its uniform also turns the frame's
/// shadow tint and outline distance off, [`uniform`]). The style's toon
/// passes by a material with a physical lobe
/// ([`StandardMaterial::has_physical_lobes`]: a clear coat, sheen,
/// transmission, iridescence, anisotropy, an `ior` other than 1.5), which
/// toon shading would drop: it keeps its physical shading and takes the
/// rest of the style. Its own `toon` still makes it toon.
pub(crate) fn styled(m: &StandardMaterial, style: &crate::MaterialStyle) -> StandardMaterial {
    let mut s = *m;
    if m.unlit != 0 || m.styled == 0 || !style.is_active() {
        return s;
    }
    if style.toon && s.toon == 0 && !m.has_physical_lobes() {
        s.toon = 1;
    }
    if s.toon != 0
        && s.gradientMap == 0
        && let Some(t) = style.gradient_map
    {
        s.gradientMap = t.slot();
    }
    if style.rim_intensity > 0.0 && s.rimIntensity <= 0.0 {
        s.rimIntensity = style.rim_intensity;
        s.rimColor = Vec3::from(style.rim_color);
        s.rimPower = style.rim_power.max(0.1);
    }
    if style.outline_width > 0.0 && s.outlineWidth <= 0.0 {
        s.outlineWidth = style.outline_width.clamp(0.0, 31.0);
        s.outlineColor = Vec3::from(style.outline_color);
    }
    if style.flat_shading && s.flatShading == 0 {
        s.flatShading = 1;
    }
    if style.wireframe && s.wireframe == 0 {
        // Over its triangles (2), not in their place: a look's vector
        // lines with the hidden ones hidden, as Battlezone and Tron drew
        // theirs. Edges alone left the scene see-through and empty (the
        // neon-vector sample: hills and sky gone, every back edge drawn).
        s.wireframe = 2;
        s.wireframeAngle = style.wireframe_angle.max(0.0);
    }
    if style.wireframe && s.wireframeColor == Vec3::ZERO {
        s.wireframeColor = Vec3::from(style.wireframe_color);
    }
    s
}

/// How a material's normal map encodes tangent-space normals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NormalEncoding {
    /// Standard RGB tangent-space XYZ.
    Xyz,
    /// Two-channel BC5 / EAC RG11 (X in R, Y in G, rebuild Z).
    Rg,
    /// Dual-plane ASTC 4x4 / BC7 / ETC2 RGBA8 (X in R, Y in A, rebuild Z).
    Ra,
}

impl NormalEncoding {
    pub(crate) fn of(format: crate::TextureFormat, normal_ra: bool) -> Self {
        if format.two_channel() {
            Self::Rg
        } else if normal_ra {
            Self::Ra
        } else {
            Self::Xyz
        }
    }

    pub(crate) fn flag(self, has_normal: bool) -> f32 {
        if !has_normal {
            return 0.0;
        }
        match self {
            Self::Xyz => 1.0,
            Self::Rg => 2.0,
            Self::Ra => 3.0,
        }
    }
}

/// Whether `m`'s shadow is alpha-hashed (shadow_pass.wgsl `shadow_hashed`):
/// a blended or transmissive material keeps out only its alpha's share of
/// the light (less what its transmission lets through), which its casters
/// draw as that share of their texels, turning each frame for TAA to
/// average. Its casters cut texels in every shadow path, with a fragment
/// stage.
pub(crate) fn casts_hashed(m: &StandardMaterial) -> bool {
    m.is_transparent() || m.is_transmissive()
}

/// The uniform for `m`.
pub(crate) fn uniform(m: &StandardMaterial, normal_encoding: NormalEncoding) -> MaterialUniform {
    let has_normal = m.normalMap != 0;
    let cutoff = if m.alphaTest > 0.0 { m.alphaTest } else { -1.0 };
    let has_base = m.map != 0 || m.draws_array_maps();
    let has_metalness = m.metalnessMap != 0;
    let has_roughness = m.roughnessMap != 0;
    let has_emissive = m.emissiveMap != 0;
    let mode = (m.flatShading != 0) as u32
        | ((m.unlit != 0) as u32) << 1
        | (m.is_transparent() as u32) << 2
        | ((m.styled == 0) as u32) << 3
        | ((m.alphaToCoverage != 0 && m.alphaTest > 0.0) as u32) << 4
        | ((m.side() != Side::Double) as u32) << 5
        | (has_base as u32) << 6
        | (has_metalness as u32) << 7
        | (has_roughness as u32) << 8
        | (has_emissive as u32) << 9
        | ((has_metalness && m.metalnessMap == m.roughnessMap) as u32) << 10
        | (casts_hashed(m) as u32) << 11
        | ((m.is_transmissive() && m.thickness > 0.0) as u32) << 12;
    let scale = if has_normal { m.normalScale } else { Vec2::ONE };
    MaterialUniform {
        base_color: [m.color.x, m.color.y, m.color.z, m.opacity],
        mr: [m.metalness, m.roughness, scale.x, scale.y],
        emissive: [
            m.emissive.x * m.emissiveIntensity,
            m.emissive.y * m.emissiveIntensity,
            m.emissive.z * m.emissiveIntensity,
            cutoff,
        ],
        flags: [
            normal_encoding.flag(has_normal),
            if m.aoMap != 0 { m.aoMapIntensity } else { -1.0 },
            m.envMapIntensity,
            mode as f32,
        ],
        toon: [
            match (m.toon != 0, m.gradientMap != 0) {
                (false, _) => 0.0,
                (true, true) => 1.0,
                (true, false) => 2.0,
            },
            m.rimIntensity,
            m.rimPower.max(0.1),
            m.flash.clamp(0.0, 1.0),
        ],
        rim: [
            m.rimColor.x,
            m.rimColor.y,
            m.rimColor.z,
            m.dissolve.clamp(0.0, 1.0),
        ],
        flash: [
            m.flashColor.x,
            m.flashColor.y,
            m.flashColor.z,
            m.dissolveEdgeWidth.max(0.0),
        ],
        dissolve: [
            m.dissolveEdgeColor.x,
            m.dissolveEdgeColor.y,
            m.dissolveEdgeColor.z,
            if m.dissolveMap != 0 {
                -m.dissolveRepeat.max(1e-3)
            } else {
                m.dissolveScale.max(1e-3)
            },
        ],
        outline: [0.0, 0.0, 0.0, m.outlineWidth.clamp(0.0, 31.0)],
        coat: [
            m.clearcoat.clamp(0.0, 1.0),
            m.clearcoatRoughness.clamp(0.0, 1.0),
            m.foliage.clamp(0.0, 1.0),
            if m.thicknessFromRoughness != 0 && m.roughnessMap != 0 {
                3.0
            } else {
                0.0
            },
        ],
        grime: [
            m.grimeColor.x,
            m.grimeColor.y,
            m.grimeColor.z,
            m.grime.clamp(0.0, 1.0),
        ],
        variation: [
            m.grimeHeight.max(0.0),
            // (material_wear.wgsl.)
            m.stains.clamp(0.0, 1.0) + 2.0 * (m.scuffs.clamp(0.0, 1.0) * 64.0).round(),
            if m.draws_array_maps() {
                0.0
            } else {
                m.stochastic.clamp(0.0, 1.0)
            },
            if m.is_transmissive() {
                m.transmission.clamp(0.0, 1.0)
            } else {
                0.0
            },
        ],
        uv: {
            let mut uv = uv_rows(&m.uv_transforms());
            uv[3][2] = m.paintDetail.clamp(0.0, 1.0);
            // (weather_surface.wgsl `weather_share`, `weather_kept`.)
            uv[3][3] = m.weathering.clamp(0.0, 1.0) + 2.0 * (m.snow.clamp(0.0, 1.0) * 64.0).round();
            uv[5][2] = m.minWidth.max(0.0);
            uv[5][3] = m.detailRepeat.max(0.0);
            uv[7][2] = m.seam_reach();
            uv[7][3] = m.seamStrength.clamp(0.0, 1.0);
            uv
        },
        custom: [[0.0; 4]; crate::MAX_SHADER_PARAMS],
        previous_custom: [[0.0; 4]; crate::MAX_SHADER_PARAMS],
        stamp: [
            0,
            m.heightRepeat.max(0.0).to_bits(),
            m.carPaint.clamp(0.0, 1.0).to_bits(),
            0,
        ],
    }
}

/// [`MaterialUniform::uv`] of `t`.
fn uv_rows(t: &[UvTransform; 5]) -> [[f32; 4]; 10] {
    let mut out = [[0.0; 4]; 10];
    for (i, t) in t.iter().enumerate() {
        let [r0, r1] = t.matrix();
        out[2 * i] = [r0[0], r0[1], r1[0], r1[1]];
        out[2 * i + 1] = [r0[2], r1[2], 0.0, 0.0];
    }
    out
}

// ── array maps ───────────────────────────────────────────────────────────

/// The array-map pipelines' WGSL: `pbr_array.wgsl` and `shadow_array.wgsl`.
const PBR_ARRAY_WGSL: &str = wgsl!("pbr_array.wgsl");
const SHADOW_ARRAY_WGSL: &str = wgsl!("shadow_array.wgsl");

/// The standard lit module's source (`lit_source`, the built-in hooks) as
/// its array-map variant: composed via [`og_gpu::shader_composer`] with
/// `ShaderDefines::ARRAY_MAPS` (converting `base_color_tex` and `normal_tex`
/// to 2D arrays sampled at `map_layer` and `normal_layer`, adding flat `layer`
/// to `VertexOut` and `PrepassOut`, and replacing the standard entry points
/// with `pbr_array.wgsl`'s).
pub(crate) fn array_lit_source(
    standard: &str,
    pcss: bool,
    without: crate::pipeline_features::Features,
) -> String {
    use og_gpu::shader_composer::{ShaderComposeRequest, ShaderDefines, compose};
    let mut hooks: Vec<(&'static str, &str)> = vec![
        (
            "array_base_color_decl",
            "@group(1) @binding(1) var base_color_tex: texture_2d_array<f32>;",
        ),
        (
            "array_normal_decl",
            "@group(1) @binding(4) var normal_tex: texture_2d_array<f32>;",
        ),
        (
            "array_map_grad_samplers",
            "fn sample_base_grad(uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> vec4<f32> { return textureSampleGrad(base_color_tex, material_sampler, uv, map_layer, gx, gy); }\n\
             fn sample_normal_grad(uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> vec4<f32> { return textureSampleGrad(normal_tex, material_sampler, uv, normal_layer, gx, gy); }",
        ),
        (
            "array_coarse_bias",
            "          coarse_sample = textureSampleBias(base_color_tex, material_sampler, base_uv, map_layer, 6.0);",
        ),
        (
            "array_vertex_out",
            "  // The instance's texture-array layer plus one (0: the material's).\n  @location(7) @interpolate(flat, either) layer: u32,",
        ),
        (
            "array_prepass_out",
            "  // The instance's texture-array layer plus one (0: the material's).\n  @location(7) @interpolate(flat, either) layer: u32,",
        ),
        ("weather_surface_stub", crate::WEATHER_SURFACE_STUB),
    ];
    if pcss {
        hooks.extend_from_slice(crate::pipeline_features::SHADOW_PCSS_HOOKS);
    }
    let disabled = without.disabled_override_names();
    let mut s = compose(&ShaderComposeRequest {
        source: standard,
        defines: ShaderDefines::ARRAY_MAPS
            .with(ShaderDefines::SHADOW_PCSS, pcss)
            .with(
                ShaderDefines::WEATHER_EXCLUDED,
                without.contains(crate::pipeline_features::Features::WEATHER),
            ),
        disabled_overrides: &disabled,
        hooks: &hooks,
        ..ShaderComposeRequest::new(standard)
    })
    .expect("valid array-map lit WGSL composition");
    s.push_str(PBR_ARRAY_WGSL);
    s
}

/// The shadow module's source (`shadow_source`, the built-in hooks) as its
/// array-map variant: composed via [`og_gpu::shader_composer`] with
/// `ShaderDefines::ARRAY_MAPS` and `shadow_array.wgsl`.
pub(crate) fn array_shadow_source(standard: &str) -> String {
    use og_gpu::shader_composer::{ShaderComposeRequest, ShaderDefines, compose};
    let hooks: [(&'static str, &str); 4] = [
        (
            "array_base_color_decl",
            "@group(1) @binding(1) var base_color_tex: texture_2d_array<f32>;",
        ),
        (
            "array_normal_decl",
            "@group(1) @binding(4) var normal_tex: texture_2d_array<f32>;",
        ),
        (
            "array_map_grad_samplers",
            "fn sample_base_grad(uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> vec4<f32> { return textureSampleGrad(base_color_tex, material_sampler, uv, map_layer, gx, gy); }\n\
             fn sample_normal_grad(uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> vec4<f32> { return textureSampleGrad(normal_tex, material_sampler, uv, normal_layer, gx, gy); }",
        ),
        (
            "array_shadow_out",
            "  @location(6) @interpolate(flat, either) layer: u32,",
        ),
    ];
    let mut s = compose(&ShaderComposeRequest {
        source: standard,
        defines: ShaderDefines::ARRAY_MAPS,
        hooks: &hooks,
        ..ShaderComposeRequest::new(standard)
    })
    .expect("valid array-map shadow WGSL composition");
    s.push_str(SHADOW_ARRAY_WGSL);
    s
}

/// The uniform `u` of an array-map material `m`: its normal map is the
/// array's (`normal_encoding`: XYZ, RG, or RA), and `uv[1].zw` hold `mapLayer`
/// and `normalMapLayer` (`array_layers` in pbr_array.wgsl).
pub(crate) fn array_uniform(
    u: &mut MaterialUniform,
    m: &StandardMaterial,
    normal_encoding: NormalEncoding,
) {
    let has_normal = m.normalMapArray != 0;
    let scale = if has_normal { m.normalScale } else { Vec2::ONE };
    u.mr[2] = scale.x;
    u.mr[3] = scale.y;
    u.flags[0] = normal_encoding.flag(has_normal);
    // Exact as f32 up to 2^24 layers.
    u.uv[1][2] = m.mapLayer.min(1 << 24) as f32;
    u.uv[1][3] = m.normalMapLayer.min(1 << 24) as f32;
}

/// The array-map variant of the standard lit, prepass and shadow
/// pipelines, made when a scene first draws a material with array maps
/// ([`StandardMaterial::draws_array_maps`]): one material group layout
/// whose base colour and normal map are 2D arrays, the variant modules,
/// and the pipelines by the standard keys, made at first use. One lit and
/// one prepass pipeline for a typical scene, one shadow pipeline per
/// (side, cutting texels).
pub(crate) struct ArrayMaps {
    /// Group 1: the standard material group with bindings 1 (base colour)
    /// and 4 (normal map) as `D2Array`.
    pub layout: wgpu::BindGroupLayout,
    /// Static and skinned, as the standard lit and prepass layouts.
    pub layouts: (wgpu::PipelineLayout, wgpu::PipelineLayout),
    pub module: wgpu::ShaderModule,
    pub shadow_module: wgpu::ShaderModule,
    /// By `(PbrKey, shadow_filter_index, Batch::own_weather)` so changing `shadow_filter` never clears.
    pub lit: std::collections::HashMap<
        (crate::PbrKey, usize, bool),
        crate::deferred::Deferred<wgpu::RenderPipeline>,
    >,
    /// By (side, skinned, dissolve, `Batch::own_weather`).
    pub prepass: std::collections::HashMap<
        (crate::Faces, bool, bool, bool),
        crate::pipeline_features::RenderVariants,
    >,
    /// Unskinned casters by (side, cutting texels: `Batch::shadow_cut`)
    /// (skinned instances carry no
    /// layer: the standard shadow pipelines draw them).
    pub shadow: std::collections::HashMap<
        (crate::Faces, bool),
        crate::deferred::Deferred<wgpu::RenderPipeline>,
    >,
    pub shadow_layouts: [wgpu::PipelineLayout; 3],
    /// One-layer stand-ins for a missing array: white, and the flat normal.
    pub white: wgpu::TextureView,
    pub flat_normal: wgpu::TextureView,
}

impl ArrayMaps {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        groups: [&wgpu::BindGroupLayout; 4],
        lit_source: String,
        shadow_source: String,
    ) -> ArrayMaps {
        let [frame_layout, fx_layout, palette_layout, shadow_bind_layout] = groups;
        let array =
            |binding| crate::texture_entry(binding, true, wgpu::TextureViewDimension::D2Array);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("material (array maps)"),
            entries: &[
                crate::uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                array(1),
                crate::tex2d(2),
                crate::tex2d(3),
                array(4),
                crate::tex2d(5),
                crate::tex2d(6),
                crate::sampler_entry(7, wgpu::SamplerBindingType::Filtering),
                crate::tex2d(8),
                crate::tex2d(9),
                crate::uniform_entry(10, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let pipeline_layout = |label, groups: &[&wgpu::BindGroupLayout]| {
            let groups: Vec<_> = groups.iter().map(|l| Some(*l)).collect();
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &groups,
                immediate_size: 0,
            })
        };
        let layouts = (
            pipeline_layout("pbr (array maps)", &[frame_layout, &layout, fx_layout]),
            pipeline_layout(
                "pbr skinned (array maps)",
                &[frame_layout, &layout, fx_layout, palette_layout],
            ),
        );
        let shadow_layouts = [
            pipeline_layout("shadow (array maps)", &[shadow_bind_layout]),
            pipeline_layout(
                "shadow dissolve (array maps)",
                &[shadow_bind_layout, &layout],
            ),
            pipeline_layout(
                "shadow skinned (array maps)",
                &[shadow_bind_layout, &layout, palette_layout],
            ),
        ];
        let solid = |label, rgba: [u8; 4]| {
            wgpu::util::DeviceExt::create_texture_with_data(
                device,
                queue,
                &wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                    // Bound as a 1-layer array (WebGPU compatibility mode infers `2d`).
                    texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &rgba,
            )
            .create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            })
        };
        ArrayMaps {
            layout,
            layouts,
            shadow_layouts,
            module: crate::shader(device, "pbr (array maps)", lit_source),
            shadow_module: crate::shader(device, "shadow (array maps)", shadow_source),
            lit: Default::default(),
            prepass: Default::default(),
            shadow: Default::default(),
            white: solid("array maps: white", [255; 4]),
            flat_normal: solid("array maps: flat normal", [128, 128, 255, 255]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TextureFormat;

    #[test]
    fn normal_encoding_of_maps_rg_ra_and_xyz() {
        assert_eq!(
            NormalEncoding::of(TextureFormat::Bc5, false),
            NormalEncoding::Rg
        );
        assert_eq!(
            NormalEncoding::of(TextureFormat::EacRg11, false),
            NormalEncoding::Rg
        );
        assert_eq!(
            NormalEncoding::of(TextureFormat::Bc5, true),
            NormalEncoding::Rg
        );

        assert_eq!(
            NormalEncoding::of(TextureFormat::Astc4x4, true),
            NormalEncoding::Ra
        );
        assert_eq!(
            NormalEncoding::of(TextureFormat::Bc7, true),
            NormalEncoding::Ra
        );
        assert_eq!(
            NormalEncoding::of(TextureFormat::Etc2Rgba8, true),
            NormalEncoding::Ra
        );

        assert_eq!(
            NormalEncoding::of(TextureFormat::Astc4x4, false),
            NormalEncoding::Xyz
        );
        assert_eq!(
            NormalEncoding::of(TextureFormat::Bc7, false),
            NormalEncoding::Xyz
        );
        assert_eq!(
            NormalEncoding::of(TextureFormat::Rgba8, false),
            NormalEncoding::Xyz
        );

        assert_eq!(NormalEncoding::Xyz.flag(false), 0.0);
        assert_eq!(NormalEncoding::Xyz.flag(true), 1.0);
        assert_eq!(NormalEncoding::Rg.flag(true), 2.0);
        assert_eq!(NormalEncoding::Ra.flag(true), 3.0);
    }
}
