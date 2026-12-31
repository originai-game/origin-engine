//! Bind group layouts and render pipeline construction.

use super::*;

/// Whether the backend views a texture (`surface`: a surface's) in its
/// format's other encoding, sRGB or plain. Missing on GL for textures and
/// on GL and Android Vulkan for surfaces, and refused at [`Tier::Compat`],
/// where a view keeps its texture's format (gpuweb's compatibility-mode
/// proposal: no format reinterpretation).
fn views_other_encoding(adapter: &wgpu::Adapter, tier: Tier, surface: bool) -> bool {
    if tier == Tier::Compat {
        return false;
    }
    let flag = if surface {
        wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS
    } else {
        wgpu::DownlevelFlags::VIEW_FORMATS
    };
    adapter.get_downlevel_capabilities().flags.contains(flag)
}

/// The sRGB view format of a non-sRGB 8-bit output, when the backend can
/// view the texture (`surface`: a surface's) in it: the overlay blends
/// there in linear light, as on an sRGB output. `None` on an sRGB output,
/// or where reinterpretation is missing, where the overlay shader encodes
/// instead.
pub(crate) fn linear_view_format(
    adapter: &wgpu::Adapter,
    tier: Tier,
    output: wgpu::TextureFormat,
    surface: bool,
) -> Option<wgpu::TextureFormat> {
    let srgb = output.add_srgb_suffix();
    (srgb != output && views_other_encoding(adapter, tier, surface)).then_some(srgb)
}

/// The plain view format of an sRGB `output`, when the backend can view
/// the texture in it: where the paint pass blends encoded values, as CSS
/// does (ui/paint.rs). `None` on a plain output, which the pass draws on
/// as it is, or where reinterpretation is missing, where the pass draws a
/// layer of its own. An output has this or a [`linear_view_format`], never
/// both.
pub(crate) fn encoded_view_format(
    adapter: &wgpu::Adapter,
    tier: Tier,
    output: wgpu::TextureFormat,
    surface: bool,
) -> Option<wgpu::TextureFormat> {
    let plain = output.remove_srgb_suffix();
    (plain != output && views_other_encoding(adapter, tier, surface)).then_some(plain)
}

pub(crate) fn shader(device: &wgpu::Device, label: &str, source: String) -> wgpu::ShaderModule {
    crate::gpu::shader_module(
        device,
        wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        },
    )
}

/// [`shader`] for a module in [`crate::UNBOUNDED_MODULES`]: every other
/// run-time check stays on. wgpu's bounding is a counter in every loop,
/// which on Metal doubles the terrain's frame time and triples the paint
/// pass's.
pub(crate) fn unbounded_shader(
    device: &wgpu::Device,
    label: &str,
    source: String,
) -> wgpu::ShaderModule {
    debug_assert!(crate::UNBOUNDED_MODULES.contains(&label), "{label}");
    let desc = wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(og_gpu::maybe_compat_wgsl(device, source.into())),
    };
    // SAFETY: without the bounding an endless loop is undefined behaviour on
    // Metal. These modules hold no game WGSL, and `tests/shader_loops.rs`
    // fails on any loop in them that is not shown to end.
    crate::deferred::recorded_module(Some(label), || unsafe {
        device.create_shader_module_trusted(
            desc,
            wgpu::ShaderRuntimeChecks {
                force_loop_bounding: false,
                ..wgpu::ShaderRuntimeChecks::checked()
            },
        )
    })
}

/// The depth test of every opaque surface the prepass also draws, in the
/// main pass and the views'. A single-sampled main pass loads the
/// prepass's depth ([`crate::post::shares_prepass_depth`]), so each
/// surface meets its own depth there and passes at equal depth, and only
/// the nearest one per pixel is shaded. Both passes place their vertices
/// with the same functions (pbr.wgsl `lit_place`) and hand the position on
/// as `@invariant`, so the depths agree to the bit.
pub(crate) const LIT_DEPTH_COMPARE: wgpu::CompareFunction = wgpu::CompareFunction::GreaterEqual;

/// The pipeline state shared by the passes that draw into the HDR target.
pub(crate) struct HdrPipeline<'a> {
    pub label: &'a str,
    pub layout: &'a wgpu::PipelineLayout,
    pub module: &'a wgpu::ShaderModule,
    pub vs: &'a str,
    pub fs: &'a str,
    pub buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    pub cull: Option<wgpu::Face>,
    pub depth_write: bool,
    pub depth_compare: wgpu::CompareFunction,
    pub blend: Option<wgpu::BlendState>,
    pub samples: u32,
    /// Alpha to coverage (with samples above 1): the fragment's alpha masks its samples.
    pub alpha_to_coverage: bool,
}

/// An untonemapped sprite's blend (`SpriteFx::tone_mapped` false): its
/// colour over the scene as alpha blending does, and the HDR target's
/// alpha (1 under the sprites, `fs_cover`) taken towards 0 by its
/// coverage, so the tonemap knows how much of each pixel to leave
/// uncurved (post.wgsl `tonemapped`). A tone-mapped sprite or glyph drawn
/// over it takes the alpha back towards 1 (`ALPHA_BLENDING`).
pub(crate) const UNTONEMAPPED_BLEND: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::SrcAlpha,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
};

/// Whether TAA's history was drawn from where the camera is now: the two
/// view-projections equal to a millionth of each entry, below what any
/// pixel could show. TAA then reads every pixel's own history texel
/// (taa.wgsl `still`), decided here rather than from the reprojection's
/// arithmetic on the GPU.
pub(crate) fn still_camera(prev: &Mat4, cur: &Mat4) -> bool {
    prev.to_cols_array()
        .iter()
        .zip(cur.to_cols_array())
        .all(|(p, c)| (p - c).abs() <= 1e-6 * c.abs().max(1.0))
}

pub(crate) fn hdr_pipeline(device: &wgpu::Device, p: HdrPipeline) -> wgpu::RenderPipeline {
    hdr_pipeline_with(device, &[], p)
}

/// [`hdr_pipeline`] made when a pass first sets it (deferred.rs), at
/// `samples` per pixel and again at the renderer's count after it changes
/// ([`Sampled::set_samples`]): `state` describes it over the layout and
/// module it is handed (its `samples` is the count it is made at).
pub(crate) fn deferred_hdr(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: impl AsModule + crate::deferred::Anywhere + 'static,
    samples: u32,
    filtered: bool,
    state: impl for<'a> Fn(&'a wgpu::PipelineLayout, &'a wgpu::ShaderModule) -> HdrPipeline<'a>
    + crate::deferred::Anywhere
    + 'static,
) -> Sampled<wgpu::RenderPipeline> {
    deferred_hdr_with(device, layout, module, samples, filtered, &[], state)
}

/// [`deferred_hdr`] with additional pipeline-overridable constants.
pub(crate) fn deferred_hdr_with(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: impl AsModule + crate::deferred::Anywhere + 'static,
    samples: u32,
    filtered: bool,
    extra: &'static [(&'static str, f64)],
    state: impl for<'a> Fn(&'a wgpu::PipelineLayout, &'a wgpu::ShaderModule) -> HdrPipeline<'a>
    + crate::deferred::Anywhere
    + 'static,
) -> Sampled<wgpu::RenderPipeline> {
    deferred_hdr_marked(
        device, layout, module, samples, filtered, false, extra, state,
    )
}

/// [`deferred_hdr`] for `Marked`-returning VFX pipelines whose marked variant
/// writes both reactive channels (`MARKS_ALL`) regardless of HDR blend.
pub(crate) fn deferred_hdr_marks_all(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: impl AsModule + crate::deferred::Anywhere + 'static,
    samples: u32,
    filtered: bool,
    state: impl for<'a> Fn(&'a wgpu::PipelineLayout, &'a wgpu::ShaderModule) -> HdrPipeline<'a>
    + crate::deferred::Anywhere
    + 'static,
) -> Sampled<wgpu::RenderPipeline> {
    deferred_hdr_marked(device, layout, module, samples, filtered, true, &[], state)
}

#[allow(clippy::too_many_arguments)]
fn deferred_hdr_marked(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: impl AsModule + crate::deferred::Anywhere + 'static,
    samples: u32,
    filtered: bool,
    marks_all: bool,
    extra: &'static [(&'static str, f64)],
    state: impl for<'a> Fn(&'a wgpu::PipelineLayout, &'a wgpu::ShaderModule) -> HdrPipeline<'a>
    + crate::deferred::Anywhere
    + 'static,
) -> Sampled<wgpu::RenderPipeline> {
    let layout = layout.clone();
    Sampled::from_render_desc(
        device,
        samples,
        if filtered { 3 } else { 1 },
        move |samples, index| {
            let mut constants = Vec::with_capacity(usize::from(filtered) + extra.len());
            if filtered {
                constants.push(("OG_SHADOW_FILTER", index as f64));
            }
            constants.extend_from_slice(extra);
            let samples = if marks_all && samples & crate::post::reactive::MARKED != 0 {
                samples | crate::post::reactive::MARKS_ALL
            } else {
                samples
            };
            hdr_pipeline_desc(
                &constants,
                wgpu::FrontFace::Ccw,
                HdrPipeline {
                    samples,
                    ..state(&layout, module.module())
                },
            )
        },
    )
}

/// The sprite pass's vertex buffers.
pub(crate) const SPRITE_BUFFERS: &[Option<wgpu::VertexBufferLayout<'static>>] =
    &[Some(SPRITE_LAYOUT)];
/// The ribbon pass's vertex buffers.
pub(crate) const RIBBON_BUFFERS: &[Option<wgpu::VertexBufferLayout<'static>>] =
    &[Some(ribbons::RIBBON_LAYOUT)];

/// [`hdr_pipeline`] with pipeline-overridable constants for both stages.
pub(crate) fn hdr_pipeline_with(
    device: &wgpu::Device,
    constants: &[(&str, f64)],
    p: HdrPipeline,
) -> wgpu::RenderPipeline {
    hdr_pipeline_facing(device, constants, wgpu::FrontFace::Ccw, p)
}

/// Owned descriptor counterpart to [`hdr_pipeline_facing`].
pub(crate) fn hdr_pipeline_desc(
    constants: &[(&str, f64)],
    front: wgpu::FrontFace,
    p: HdrPipeline,
) -> crate::deferred::OwnedRenderPipelineDesc {
    use std::borrow::Cow;
    crate::deferred::note(|| format!("{} {}/{} {constants:?}", p.label, p.vs, p.fs));
    // Made for the main pass under TAA with the reactive target beside
    // the HDR one (post/reactive.rs).
    let (samples, reactive) = crate::post::reactive::split(p.samples, p.blend);
    let mut targets = Vec::with_capacity(1 + usize::from(reactive.is_some()));
    targets.push(Some(wgpu::ColorTargetState {
        format: HDR_FORMAT,
        blend: p.blend,
        write_mask: wgpu::ColorWrites::ALL,
    }));
    if let Some(reactive) = reactive {
        targets.push(Some(reactive));
    }
    let overrides: Vec<(Cow<'static, str>, f64)> = constants
        .iter()
        .map(|&(k, v)| (Cow::Owned(k.to_string()), v))
        .collect();
    crate::deferred::OwnedRenderPipelineDesc {
        label: Cow::Owned(p.label.to_string()),
        layout: Some(p.layout.clone()),
        vertex_module: p.module.clone(),
        vertex_entry: Cow::Owned(p.vs.to_string()),
        vertex_buffers: p
            .buffers
            .iter()
            .map(|b| {
                b.clone()
                    .map(crate::deferred::OwnedVertexBufferLayout::from)
            })
            .collect(),
        vertex_overrides: overrides.clone(),
        primitive: wgpu::PrimitiveState {
            front_face: front,
            cull_mode: p.cull,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(p.depth_write),
            depth_compare: Some(p.depth_compare),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            alpha_to_coverage_enabled: p.alpha_to_coverage && samples > 1,
            ..Default::default()
        },
        fragment: Some(crate::deferred::OwnedFragmentState {
            module: p.module.clone(),
            entry_point: Cow::Owned(p.fs.to_string()),
            overrides,
            targets,
        }),
        multiview_mask: None,
    }
}

/// [`hdr_pipeline_with`] taking `front` as the front winding: a batch's
/// ([`Faces::front`]).
pub(crate) fn hdr_pipeline_facing(
    device: &wgpu::Device,
    constants: &[(&str, f64)],
    front: wgpu::FrontFace,
    p: HdrPipeline,
) -> wgpu::RenderPipeline {
    hdr_pipeline_desc(constants, front, p).compile_sync(device)
}

/// Whether `adapter` can render the HDR target and depth with 4x MSAA and resolve it.
pub(crate) fn supports_msaa(adapter: &wgpu::Adapter) -> bool {
    let hdr = adapter.get_texture_format_features(HDR_FORMAT).flags;
    let depth = adapter.get_texture_format_features(DEPTH_FORMAT).flags;
    hdr.sample_count_supported(MSAA_SAMPLES)
        && hdr.contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE)
        && depth.sample_count_supported(MSAA_SAMPLES)
}

/// The clear colour of a pass for the scene's background (black under a sky).
pub(crate) fn background_clear(background: &Background) -> wgpu::Color {
    match background {
        Background::Color(c) => wgpu::Color {
            r: c.x as f64,
            g: c.y as f64,
            b: c.z as f64,
            a: 1.0,
        },
        Background::Sky | Background::Procedural => wgpu::Color::BLACK,
    }
}

pub(crate) fn cull_mode(side: Side) -> Option<wgpu::Face> {
    match side {
        Side::Front => Some(wgpu::Face::Back),
        Side::Back => Some(wgpu::Face::Front),
        Side::Double => None,
    }
}

/// The faces a batch draws: its material's [`Side`], and whether its
/// instances mirror the mesh (a transform with a negative determinant:
/// `instances.rs` keeps them runs of their own). A mirrored triangle winds
/// the other way as seen, so a mirrored batch's pipelines take clockwise
/// as the front: what they cull and what their fragments read as
/// `front_facing` are then the mesh's own sides (glTF's rule for a node
/// with a negative determinant; three.js turns `frontFace` the same way).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Faces {
    pub side: Side,
    pub mirrored: bool,
    /// Its material's shader draws a surface of its own in the mesh's box
    /// (`shape_at`, shape.wgsl), over the box's far faces.
    pub shape: bool,
}

impl From<Side> for Faces {
    /// `side` of an unmirrored batch.
    fn from(side: Side) -> Self {
        Self {
            side,
            mirrored: false,
            shape: false,
        }
    }
}

impl Faces {
    /// The winding its pipelines take as the front.
    pub(crate) fn front(self) -> wgpu::FrontFace {
        if self.mirrored {
            wgpu::FrontFace::Cw
        } else {
            wgpu::FrontFace::Ccw
        }
    }

    /// The faces its lit pipelines cull ([`cull_mode`]).
    pub(crate) fn cull(self) -> Option<wgpu::Face> {
        cull_mode(self.side)
    }

    /// [`Faces::front`] and `cull` as a pipeline's primitive state.
    pub(crate) fn primitive(self, cull: Option<wgpu::Face>) -> wgpu::PrimitiveState {
        wgpu::PrimitiveState {
            front_face: self.front(),
            cull_mode: cull,
            ..Default::default()
        }
    }
}

/// Owned descriptor for the standard or the physical lit shader (whose
/// vertex stages also hand on the model's scale).
pub(crate) fn lit_pipeline_desc(
    layouts: (&wgpu::PipelineLayout, &wgpu::PipelineLayout),
    module: &wgpu::ShaderModule,
    (faces, transparent, skinned, cut): PbrKey,
    samples: u32,
    physical: bool,
    // The features left out (pipeline_features.rs), the effect shader's
    // among them.
    off: &[(&'static str, f64)],
) -> crate::deferred::OwnedRenderPipelineDesc {
    let plain = [Some(VERTEX_LAYOUT), Some(INSTANCE_LAYOUT)];
    let mut constants = off.to_vec();
    let discard = cut != Cut::No;
    if !discard {
        constants.push(("DISCARD", 0.0));
    }
    if faces.shape {
        constants.push(("ANALYTIC", 1.0));
    }
    let skin = [
        Some(VERTEX_LAYOUT),
        Some(skin::SKINNED_INSTANCE_LAYOUT),
        Some(skin::SKIN_VERTEX_LAYOUT),
    ];
    hdr_pipeline_desc(
        &constants,
        faces.front(),
        HdrPipeline {
            // Only alpha-tested / dissolving opaque pipelines need alpha-to-coverage;
            // disabling it on non-discarding opaque pipelines preserves hardware Early-Z / Hi-Z.
            alpha_to_coverage: !transparent && discard,
            label: match (physical, transparent) {
                (false, false) => "pbr",
                (false, true) => "pbr blended",
                (true, false) => "physical",
                (true, true) => "physical blended",
            },
            layout: if skinned { layouts.1 } else { layouts.0 },
            module,
            vs: match (physical, skinned) {
                _ if faces.shape => "vs_shape",
                (false, false) => "vs",
                (false, true) => "vs_skinned",
                (true, false) => "vs_physical",
                (true, true) => "vs_physical_skinned",
            },
            fs: if faces.shape { "fs_shape" } else { "fs" },
            buffers: if skinned { &skin } else { &plain },
            cull: faces.cull(),
            // Blended surfaces test against the opaque depth but do not write
            // it, nor does a cut-out the prepass placed (`Cut::Over`).
            depth_write: !transparent && cut != Cut::Over,
            depth_compare: if transparent {
                wgpu::CompareFunction::Greater
            } else {
                LIT_DEPTH_COMPARE
            },
            blend: transparent.then_some(wgpu::BlendState::ALPHA_BLENDING),
            samples,
        },
    )
}

/// Owned descriptor for the lean lit pipeline of a plain material ([`GpuMaterial::lean`]).
pub(crate) fn lean_pipeline_desc(
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    (faces, dissolve, compact): LeanKey,
    samples: u32,
    // The features left out (pipeline_features.rs), the effect shader's
    // among them.
    off: &[(&'static str, f64)],
) -> crate::deferred::OwnedRenderPipelineDesc {
    let mut constants = off.to_vec();
    if !dissolve {
        constants.push(("DISCARD", 0.0));
    }
    hdr_pipeline_desc(
        &constants,
        faces.front(),
        HdrPipeline {
            alpha_to_coverage: false,
            label: if compact {
                "pbr lean compact"
            } else {
                "pbr lean"
            },
            layout,
            module,
            vs: if compact {
                "vs_lean_compact"
            } else {
                "vs_lean"
            },
            fs: "fs_lean",
            buffers: &[
                Some(if compact {
                    compact::LEAN_LAYOUT
                } else {
                    LEAN_VERTEX_LAYOUT
                }),
                Some(INSTANCE_LAYOUT),
            ],
            cull: faces.cull(),
            depth_write: true,
            depth_compare: LIT_DEPTH_COMPARE,
            blend: None,
            samples,
        },
    )
}

/// `PrevIn` in pbr.wgsl: the previous transform (motion vectors).
const PREV_INSTANCE_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: INSTANCE_STRIDE,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![11 => Float32x3, 12 => Float32x3, 13 => Float32x3, 14 => Float32x3],
};

/// The depth-normal prepass pipeline for (side, skinned, discard); `lean`:
/// a plain material's (unskinned, `pbr_lean.wgsl`'s entry points), as
/// `Some(compact)`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn prepass_pipeline(
    device: &wgpu::Device,
    layouts: (&wgpu::PipelineLayout, &wgpu::PipelineLayout),
    module: &wgpu::ShaderModule,
    faces: Faces,
    skinned: bool,
    discard: bool,
    lean: Option<bool>,
    // The meshlet path's (vertex, fragment) entry points: no vertex
    // buffers (meshlet.wgsl pulls its vertices); with the third true, the
    // analytic gradients (pbr_fs.wgsl `ANALYTIC`: the visibility buffer's
    // resolve).
    meshlet: Option<(&str, &str, bool)>,
    // The features left out (pipeline_features.rs).
    off: &[(&'static str, f64)],
) -> wgpu::RenderPipeline {
    prepass_variant_desc(
        layouts, module, faces, skinned, discard, lean, meshlet, None, off,
    )
    .compile_sync(device)
}

/// Owned descriptor counterpart to [`prepass_pipeline`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn prepass_pipeline_desc(
    layouts: (&wgpu::PipelineLayout, &wgpu::PipelineLayout),
    module: &wgpu::ShaderModule,
    faces: Faces,
    skinned: bool,
    discard: bool,
    lean: Option<bool>,
    meshlet: Option<(&str, &str, bool)>,
    off: &[(&'static str, f64)],
) -> crate::deferred::OwnedRenderPipelineDesc {
    prepass_variant_desc(
        layouts, module, faces, skinned, discard, lean, meshlet, None, off,
    )
}

/// Owned descriptor for the surface prepass pipeline.
pub(crate) fn surface_prepass_pipeline_desc(
    layouts: (&wgpu::PipelineLayout, &wgpu::PipelineLayout),
    module: &wgpu::ShaderModule,
    faces: Faces,
    array: bool,
    off: &[(&'static str, f64)],
) -> crate::deferred::OwnedRenderPipelineDesc {
    prepass_variant_desc(
        layouts,
        module,
        faces,
        false,
        true,
        None,
        None,
        Some(if array {
            "vs_prepass_surface_array"
        } else {
            "vs_prepass_surface"
        }),
        off,
    )
}

#[allow(clippy::too_many_arguments)]
fn prepass_variant_desc(
    layouts: (&wgpu::PipelineLayout, &wgpu::PipelineLayout),
    module: &wgpu::ShaderModule,
    faces: Faces,
    skinned: bool,
    discard: bool,
    lean: Option<bool>,
    meshlet: Option<(&str, &str, bool)>,
    surface: Option<&str>,
    off: &[(&'static str, f64)],
) -> crate::deferred::OwnedRenderPipelineDesc {
    use std::borrow::Cow;
    let compact = lean.unwrap_or(false);
    let lean = lean.is_some();
    let plain = [
        Some(match (lean, compact) {
            (true, true) => compact::POSITION_NORMAL_LAYOUT,
            (true, false) => POSITION_NORMAL_LAYOUT,
            (false, _) => VERTEX_LAYOUT,
        }),
        Some(INSTANCE_LAYOUT),
        Some(PREV_INSTANCE_LAYOUT),
    ];
    let surface_vertices = [
        Some(VERTEX_LAYOUT),
        Some(INSTANCE_LAYOUT),
        Some(PREV_INSTANCE_LAYOUT),
        Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![9 => Float32x3],
        }),
    ];
    let mut constants = off.to_vec();
    if !discard {
        constants.push(("DISCARD", 0.0));
    }
    if faces.shape || meshlet.is_some_and(|m| m.2) {
        constants.push(("ANALYTIC", 1.0));
    }
    let overrides: Vec<(Cow<'static, str>, f64)> = constants
        .iter()
        .map(|&(k, v)| (Cow::Borrowed(k), v))
        .collect();
    let skin = [
        Some(VERTEX_LAYOUT),
        Some(skin::SKINNED_INSTANCE_LAYOUT),
        Some(skin::SKIN_VERTEX_LAYOUT),
    ];
    let target = |format| {
        Some(wgpu::ColorTargetState {
            format,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        })
    };
    crate::deferred::note(|| {
        let skin = if skinned { " skinned" } else { "" };
        let lean = if lean { " lean" } else { "" };
        format!("prepass{lean}{skin} {constants:?}")
    });
    let buffers: &[Option<wgpu::VertexBufferLayout<'_>>] = match (meshlet.is_some(), skinned) {
        _ if surface.is_some() => &surface_vertices,
        (true, _) => &[],
        (false, true) => &skin,
        (false, false) => &plain,
    };
    let vs_entry: Cow<'static, str> = match (skinned, lean) {
        _ if let Some(vs) = surface => Cow::Owned(vs.to_string()),
        _ if let Some((vs, _, _)) = meshlet => Cow::Owned(vs.to_string()),
        _ if faces.shape => Cow::Borrowed("vs_prepass_shape"),
        (true, _) => Cow::Borrowed("vs_prepass_skinned"),
        (false, true) if compact => Cow::Borrowed("vs_prepass_lean_compact"),
        (false, true) => Cow::Borrowed("vs_prepass_lean"),
        (false, false) => Cow::Borrowed("vs_prepass"),
    };
    let fs_entry: Cow<'static, str> = match meshlet {
        Some((_, fs, _)) => Cow::Owned(fs.to_string()),
        None if faces.shape => Cow::Borrowed("fs_prepass_shape"),
        None if lean && !skinned => Cow::Borrowed("fs_prepass_lean"),
        None => Cow::Borrowed("fs_prepass"),
    };
    crate::deferred::OwnedRenderPipelineDesc {
        label: Cow::Borrowed(if lean { "prepass lean" } else { "prepass" }),
        layout: Some(if skinned {
            layouts.1.clone()
        } else {
            layouts.0.clone()
        }),
        vertex_module: module.clone(),
        vertex_entry: vs_entry,
        vertex_buffers: buffers
            .iter()
            .map(|b| {
                b.clone()
                    .map(crate::deferred::OwnedVertexBufferLayout::from)
            })
            .collect(),
        vertex_overrides: overrides.clone(),
        primitive: faces.primitive(faces.cull()),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(crate::deferred::OwnedFragmentState {
            module: module.clone(),
            entry_point: fs_entry,
            overrides,
            targets: vec![
                target(post::GBUFFER_FORMAT),
                target(post::LINDEPTH_FORMAT),
                target(post::OUTLINE_FORMAT),
                target(post::MOTION_DEPTH_FORMAT),
            ],
        }),
        multiview_mask: None,
    }
}

/// Owned descriptor for the shadow pipeline for casters drawn with (side,
/// skinned, dissolve, coat); `hooked`: with the module's material shader.
pub(crate) fn shadow_pipeline_desc(
    device: &wgpu::Device,
    layouts: &[wgpu::PipelineLayout; 3],
    module: &wgpu::ShaderModule,
    (faces, skinned, dissolve, coat): ShadowKey,
    hooked: bool,
    compact: bool,
) -> crate::deferred::OwnedRenderPipelineDesc {
    use std::borrow::Cow;
    let lean = !skinned && !dissolve && !hooked && !coat;
    let compact = lean && compact;
    let plain = [
        Some(match (lean, compact) {
            (_, true) => compact::POSITION_LAYOUT,
            (true, false) => POSITION_LAYOUT,
            (false, false) => VERTEX_LAYOUT,
        }),
        Some(INSTANCE_LAYOUT),
    ];
    let skin = [
        Some(VERTEX_LAYOUT),
        Some(skin::SKINNED_INSTANCE_LAYOUT),
        Some(skin::SKIN_VERTEX_LAYOUT),
    ];
    let layout = match (skinned, dissolve || hooked) {
        (true, _) => &layouts[2],
        (false, true) => &layouts[1],
        (false, false) => &layouts[0],
    };
    let buffers: &[Option<wgpu::VertexBufferLayout<'_>>] = if skinned { &skin } else { &plain };
    let fs_entry = match (hooked, dissolve) {
        _ if faces.shape => Some("fs_shape"),
        (true, _) => Some("fs_hooked"),
        (false, true) => Some("fs_dissolve"),
        (false, false) => None,
    };
    crate::deferred::OwnedRenderPipelineDesc {
        label: Cow::Borrowed("shadow"),
        layout: Some(layout.clone()),
        vertex_module: module.clone(),
        vertex_entry: Cow::Borrowed(match (skinned, hooked) {
            _ if faces.shape => "vs_shape",
            (true, true) => "vs_skinned_hooked",
            (true, false) => "vs_skinned",
            (false, true) => "vs_hooked",
            (false, false) if compact => "vs_lean_compact",
            (false, false) if lean => "vs_lean",
            (false, false) => "vs",
        }),
        vertex_buffers: buffers
            .iter()
            .map(|b| {
                b.clone()
                    .map(crate::deferred::OwnedVertexBufferLayout::from)
            })
            .collect(),
        vertex_overrides: if coat {
            vec![(Cow::Borrowed("OG_COAT"), 1.0)]
        } else {
            Vec::new()
        },
        primitive: wgpu::PrimitiveState {
            unclipped_depth: device
                .features()
                .contains(wgpu::Features::DEPTH_CLIP_CONTROL),
            ..faces.primitive(crate::caster_cull(faces.side))
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            // Hair reads its shadow past the strand it is on (coat.wgsl).
            bias: if coat {
                Default::default()
            } else {
                crate::caster_depth().bias
            },
            ..crate::caster_depth()
        }),
        multisample: Default::default(),
        fragment: fs_entry.map(|entry| crate::deferred::OwnedFragmentState {
            module: module.clone(),
            entry_point: Cow::Borrowed(entry),
            overrides: Vec::new(),
            targets: Vec::new(),
        }),
        multiview_mask: None,
    }
}

/// [`shadow_pipeline`]'s state for the meshlet path's casters
/// (`meshlet_shadow.wgsl`), pulled with no vertex buffer: the lean entry
/// points, or with `full` the whole vertex and the alpha-tested and
/// dissolving casters' fragment.
pub(crate) fn meshlet_shadow_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    faces: Faces,
    full: bool,
) -> wgpu::RenderPipeline {
    crate::traffic::create_render_pipeline(
        device,
        &wgpu::RenderPipelineDescriptor {
            label: Some("shadow meshlet"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(if full {
                    "vs_meshlet"
                } else {
                    "vs_meshlet_lean"
                }),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                unclipped_depth: device
                    .features()
                    .contains(wgpu::Features::DEPTH_CLIP_CONTROL),
                ..faces.primitive(crate::caster_cull(faces.side))
            },
            depth_stencil: Some(crate::caster_depth()),
            multisample: Default::default(),
            fragment: crate::caster_fragment(module, full.then_some("fs_dissolve")),
            multiview_mask: None,
            cache: crate::pipeline_cache::of(device).as_ref(),
        },
    )
}

/// The depth prepass's pipelines: the standard and the lean ones by key,
/// and stylise's object pass.
pub(crate) struct PrepassState {
    /// Prepass pipelines by (side, skinned, discard).
    pub(crate) prepass_pipelines:
        FxHashMap<(Faces, bool, bool), pipeline_features::Variants<Deferred<wgpu::RenderPipeline>>>,
    /// Their prepass pipelines by (side, dissolve, compact).
    pub(crate) lean_prepass_pipelines:
        FxHashMap<(Faces, bool, bool), pipeline_features::Variants<Deferred<wgpu::RenderPipeline>>>,
    /// Stylise's object pass, made the first frame a pattern is laid in
    /// object space (`stylise_object.rs`).
    pub(crate) stylise_object: Option<stylise_object::ObjectPass>,
}

/// The lit passes' pipelines: the standard, lean and physical ones by key,
/// their layouts and shader, the array maps' variants, and the features a
/// scene used that the renderer was made without.
pub(crate) struct LitPipelines {
    pub(crate) pbr_layout: wgpu::PipelineLayout,
    pub(crate) pbr_skinned_layout: wgpu::PipelineLayout,
    /// Parsed when the first lit pipeline is made (deferred.rs).
    pub(crate) pbr_shader: deferred::Module,
    pub(crate) pbr_pipelines:
        FxHashMap<PbrKey, pipeline_features::Variants<Deferred<wgpu::RenderPipeline>>>,
    /// Whether the last frame prepared drew every batch with the effect
    /// shader (screen-space AO or GI, decals: `prepare_frame_pipelines`):
    /// the variant [`Renderer::warm`] makes for plain materials.
    pub(crate) plain_effects: bool,
    /// The frame's prepass gathers the probes' light for every pixel of the
    /// opaque pass ([`crate::Renderer::camera_features`]).
    pub(crate) screened: bool,
    /// The scene draws lit from another place than the camera's (a capture, a
    /// view, a mirror), now or later: pipelines are made with a gather of
    /// their own as well, before the first such pass would wait for them.
    pub(crate) gathers: bool,
    /// The lean lit pipelines of plain materials, made at first use.
    pub(crate) lean_pipelines:
        FxHashMap<LeanKey, pipeline_features::Variants<Deferred<wgpu::RenderPipeline>>>,
    /// The physical lit pipelines, made when a scene first draws a physical
    /// material (`physical.rs`).
    pub(crate) physical: Option<physical::PhysicalPipelines>,
    /// The pass that packs materials' maps (`physical.rs`).
    pub(crate) packer: Option<physical::Packer>,
    /// The blurs of the light under the surfaces that scatter it, made when
    /// a frame first shows one.
    pub(crate) diffusion: Option<crate::diffusion::Diffusion>,
    /// What blends the joints between objects, made when a frame first shows
    /// two that join.
    pub(crate) joins: Option<crate::joins::Joins>,
    /// The array-map variant of the lit, prepass and shadow pipelines, made
    /// when a scene first draws a material with array maps (`material.rs`).
    pub(crate) array_maps: Option<material::ArrayMaps>,
    /// Native `Tier::Full` bindless material table (`bindless.rs`).
    pub(crate) bindless: Option<crate::bindless::BindlessTable>,
    /// The features the renderer was made without that a scene used
    /// ([`RenderDesc::without`]): the log said so once for each.
    pub(crate) warned_without: LitFeatures,
}
