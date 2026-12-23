//! The reactive target: where the temporal resolves (TAA, FSR 3.1) trust
//! their history less. What the frame draws without a depth or velocity of
//! its own in the prepass (blended meshes, particles and effect meshes of
//! every blend, strips, billboards and added sprites, the half-resolution
//! effects) has no motion the history could follow, so it leaves its mark
//! here, at the render resolution, by `max`: the share of the pixel it
//! covers (r) and the light it adds or takes away (g, luminance).
//!
//! Where the device blends two colour targets each its own way (MRT and
//! independent blending: [`Marking::Attached`]) the target lies beside the
//! HDR one in the main pass's parts after its opaque surfaces, and every
//! draw there marks it as it draws: its pipeline is the twin made
//! [`MARKED`] (`Sampled::extra`, [`Twin`]), its fragment entry outputs its
//! colour and its mark (oit.wgsl `marked`), and [`mask`] writes the mark
//! its blend calls for (none for what keeps its history: text, lines,
//! plates, fog, alpha sprites). The OIT resolve marks its coverage, the
//! half-resolution composite its coverage and light. Nothing is drawn
//! twice. Elsewhere ([`Marking::Pass`]) a pass of its own after the main
//! one (`draw_reactive.rs`), against its depth, draws the marks: the OIT
//! surfaces from the revealage ([`OitStamp`]), the half-resolution effects
//! from their target, every other surface again through its module's
//! cheap `*_reactive` entry ([`pipeline`]: coverage and unlit light, no
//! lighting or shadows).
//!
//! The resolves read it with `reactive.wgsl` `reactivity`: the larger of
//! the coverage and the light's share of the pixel's own (scaled by
//! `REACTIVE_LIGHT`), at most `REACTIVE_CAP`, after AMD's guidance for
//! FSR's reactive mask (alpha blending by its alpha, added light by its
//! share of the result, never quite 1, which is for what has no history at
//! all).

use crate::HdrPipeline;
use crate::deferred::Deferred;
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::Mutex;

/// r: the coverage, g: the light (luminance) added or taken away.
pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;

/// The resolves' reading of the target (TAA's module and FSR's).
pub(crate) const WGSL: &str = wgsl!("reactive.wgsl");

/// The order-independent pass's mark (`oit_reactive.wgsl`).
const OIT_WGSL: &str = wgsl!("oit_reactive.wgsl");

/// Every mark kept by `max`, whatever order they are drawn in.
const MAX: wgpu::BlendComponent = wgpu::BlendComponent {
    src_factor: wgpu::BlendFactor::One,
    dst_factor: wgpu::BlendFactor::One,
    operation: wgpu::BlendOperation::Max,
};

/// What a pipeline is made at (its sample count with this added) to draw
/// in the main pass with the reactive target beside the HDR one: one
/// sample, its own colour target, then [`marked`] (`Sampled::extra`).
pub(crate) const MARKED: u32 = crate::deferred::EXTRA_TARGET;

/// With [`MARKED`]: the whole mark written whatever the blend (a composite
/// of what keeps its own coverage and light: the half-resolution effects).
pub(crate) const MARKS_ALL: u32 = 1 << 17;

/// A pipeline's sample count, and the reactive target beside its HDR one
/// when it is made [`MARKED`].
pub(crate) fn split(
    samples: u32,
    blend: Option<wgpu::BlendState>,
) -> (u32, Option<wgpu::ColorTargetState>) {
    let target = (samples & MARKED != 0).then(|| {
        if samples & MARKS_ALL != 0 {
            marked_as(wgpu::ColorWrites::RED | wgpu::ColorWrites::GREEN)
        } else {
            marked(blend)
        }
    });
    (samples & !(MARKED | MARKS_ALL), target)
}

/// What a draw of blend `blend` writes of its fragment's mark (location 1,
/// oit.wgsl `reactive_of`): light added or taken away (src times a factor,
/// dst kept: added, subtracted) its green, a darkening (src times dst:
/// multiplied) its red, nothing else: what draws over the scene by its
/// alpha in the main pass's last part (text, lines, plates, the fog, alpha
/// sprites, which keep their history) writes none and need not output it.
pub(crate) fn mask(blend: Option<wgpu::BlendState>) -> wgpu::ColorWrites {
    use wgpu::BlendFactor as F;
    match blend.map(|b| b.color) {
        Some(c) if c.dst_factor == F::One && c.src_factor != F::Zero => wgpu::ColorWrites::GREEN,
        Some(c) if c.src_factor == F::Dst => wgpu::ColorWrites::RED,
        _ => wgpu::ColorWrites::empty(),
    }
}

/// The reactive target beside the HDR one of a pipeline of blend `blend`
/// ([`MARKED`]), writing what [`mask`] says.
pub(crate) fn marked(blend: Option<wgpu::BlendState>) -> wgpu::ColorTargetState {
    marked_as(mask(blend))
}

/// The reactive target beside the HDR one, writing `mask`.
pub(crate) fn marked_as(mask: wgpu::ColorWrites) -> wgpu::ColorTargetState {
    wgpu::ColorTargetState {
        format: FORMAT,
        blend: Some(wgpu::BlendState {
            color: MAX,
            alpha: MAX,
        }),
        write_mask: mask,
    }
}

/// `pipeline`'s cell for draws in the main pass's part with the reactive
/// target (`marked`, [`Sampled::extra`](crate::deferred::Sampled::extra))
/// or elsewhere.
pub(crate) fn cell(
    pipeline: &crate::deferred::Sampled<wgpu::RenderPipeline>,
    marked: bool,
) -> &crate::deferred::Deferred<wgpu::RenderPipeline> {
    if marked {
        pipeline.extra()
    } else {
        pipeline.cell()
    }
}

/// What a draw takes of [`cell`].
pub(crate) fn pick(
    pipeline: &crate::deferred::Sampled<wgpu::RenderPipeline>,
    marked: bool,
) -> Option<&wgpu::RenderPipeline> {
    cell(pipeline, marked).get()
}

/// A pipeline made at once, and its twin [`MARKED`] made when a draw in
/// the main pass's part with the reactive target first asks for it.
pub(crate) struct Twin {
    plain: wgpu::RenderPipeline,
    marked: Deferred<wgpu::RenderPipeline>,
}

impl Twin {
    /// `make` at `samples` now; at `1 | MARKED` later.
    pub fn new(
        samples: u32,
        make: impl Fn(u32) -> wgpu::RenderPipeline + crate::deferred::AnywhereOnce + 'static,
    ) -> Twin {
        Twin {
            plain: make(samples),
            marked: Deferred::anywhere(move || make(1 | MARKED)),
        }
    }

    /// The pipeline for a draw with the reactive target (`marked`) or
    /// without; `None` while the marked one compiles in a frame that does
    /// not wait.
    pub fn get(&self, marked: bool) -> Option<&wgpu::RenderPipeline> {
        if marked {
            self.marked.get()
        } else {
            Some(&self.plain)
        }
    }
}

/// How a frame's main pass marks the reactive target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Marking {
    /// No reactive target (no TAA).
    None,
    /// The target beside the HDR one in the part of the main pass after
    /// its opaque surfaces: every draw there marks it as it draws
    /// ([`MARKED`]; MRT and independent blending).
    Attached,
    /// A pass of its own after the main one draws the marks again
    /// through each module's cheap `*_reactive` entry (one colour target).
    Pass,
}

impl Marking {
    /// Whether the main pass's part after its opaque surfaces carries the
    /// target ([`Marking::Attached`]).
    pub fn attached(self) -> bool {
        self == Marking::Attached
    }

    /// What a pipeline drawn in that part is made at: `samples`, [`MARKED`]
    /// when it carries the target.
    pub fn samples(self, samples: u32) -> u32 {
        if self.attached() { 1 | MARKED } else { samples }
    }
}

/// The reactive pass's one colour target.
pub(crate) fn target() -> [Option<wgpu::ColorTargetState>; 1] {
    [Some(wgpu::ColorTargetState {
        format: FORMAT,
        blend: Some(wgpu::BlendState {
            color: MAX,
            alpha: MAX,
        }),
        write_mask: wgpu::ColorWrites::RED | wgpu::ColorWrites::GREEN,
    })]
}

/// The main pass's depth, tested as `compare` and never written.
pub(crate) fn depth(compare: wgpu::CompareFunction) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: crate::DEPTH_FORMAT,
        depth_write_enabled: Some(false),
        depth_compare: Some(compare),
        stencil: Default::default(),
        bias: Default::default(),
    }
}

/// The reactive variant of a blended HDR pipeline `p` (its module, vertex
/// state, culling and depth test): the fragment entry `{fs}_reactive`
/// into the reactive target, one sample (temporal resolves draw no MSAA),
/// no depth write.
pub(crate) fn pipeline(
    device: &wgpu::Device,
    constants: &[(&str, f64)],
    p: HdrPipeline,
) -> wgpu::RenderPipeline {
    let options = wgpu::PipelineCompilationOptions {
        constants,
        ..Default::default()
    };
    let fs = format!("{}_reactive", p.fs);
    crate::deferred::note(|| format!("{} (reactive) {}/{fs} {constants:?}", p.label, p.vs));
    crate::traffic::create_render_pipeline(
        device,
        &wgpu::RenderPipelineDescriptor {
            label: Some(&format!("{} (reactive)", p.label)),
            layout: Some(p.layout),
            vertex: wgpu::VertexState {
                module: p.module,
                entry_point: Some(p.vs),
                compilation_options: options.clone(),
                buffers: p.buffers,
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: p.cull,
                ..Default::default()
            },
            depth_stencil: Some(depth(p.depth_compare)),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: p.module,
                entry_point: Some(&fs),
                compilation_options: options,
                targets: &target(),
            }),
            multiview_mask: None,
            cache: crate::pipeline_cache::of(device).as_ref(),
        },
    )
}

/// The reactive pipelines of one family of draws, by key, each made when
/// the reactive pass first draws with it (a frame without TAA makes none).
pub(crate) struct Pipelines<K> {
    made: Mutex<HashMap<K, Deferred<wgpu::RenderPipeline>>>,
}

impl<K> Default for Pipelines<K> {
    fn default() -> Self {
        Pipelines {
            made: Mutex::new(HashMap::new()),
        }
    }
}

impl<K: Eq + Hash> Pipelines<K> {
    /// The pipeline of `key`, by the frame's policy (`Deferred::get`):
    /// `None` while it compiles in a frame that does not wait. The first
    /// time, `make` describes it on `device` (off the renderer's thread
    /// where the host compiles so).
    pub fn get(
        &self,
        device: &wgpu::Device,
        key: K,
        make: impl Fn(&wgpu::Device) -> wgpu::RenderPipeline + crate::deferred::AnywhereOnce + 'static,
    ) -> Option<wgpu::RenderPipeline> {
        let mut made = self.made.lock().expect("reactive pipelines");
        made.entry(key)
            .or_insert_with(|| {
                let device = device.clone();
                Deferred::anywhere(move || make(&device))
            })
            .get()
            .cloned()
    }

    /// Retains only cached reactive pipelines matching `keep`.
    pub fn retain(&self, mut keep: impl FnMut(&K) -> bool) {
        self.made
            .lock()
            .expect("reactive pipelines")
            .retain(|k, _| keep(k));
    }
}

/// The order-independent pass's mark: one minus the revealages (the tail's
/// and the front layer's), its coverage, over the whole target.
pub(crate) struct OitStamp {
    layout: wgpu::BindGroupLayout,
    pipeline: Deferred<wgpu::RenderPipeline>,
    bind_cache: std::cell::RefCell<
        crate::gpu::bind_cache::SingleBindCache<(wgpu::TextureView, wgpu::TextureView)>,
    >,
}

/// The mark's module (shaders.rs validates it).
pub(crate) fn oit_source() -> String {
    super::fullscreen_source(OIT_WGSL)
}

impl OitStamp {
    pub(crate) fn new(device: &wgpu::Device) -> OitStamp {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("oit reactive"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("oit reactive"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = crate::deferred::module(device, "oit reactive", oit_source());
        let device = device.clone();
        let pipeline = Deferred::anywhere(move || {
            crate::traffic::create_render_pipeline(
                &device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("oit reactive"),
                    layout: Some(&pl),
                    vertex: wgpu::VertexState {
                        module: module.get(),
                        entry_point: Some("vs"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: Some(depth(wgpu::CompareFunction::Always)),
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: module.get(),
                        entry_point: Some("fs_oit_reactive"),
                        compilation_options: Default::default(),
                        targets: &target(),
                    }),
                    multiview_mask: None,
                    cache: crate::pipeline_cache::of(&device).as_ref(),
                },
            )
        });
        OitStamp {
            layout,
            pipeline,
            bind_cache: Default::default(),
        }
    }

    /// Marks the coverage and emitted light of the OIT pass's `reveal` and
    /// `emit` (`oit.reveal`, `oit.emit`, one sample) in the open reactive pass;
    /// its group 0 is left as this.
    pub(crate) fn draw(
        &self,
        device: &wgpu::Device,
        pass: &mut wgpu::RenderPass<'_>,
        reveal: &wgpu::TextureView,
        emit: &wgpu::TextureView,
    ) -> u32 {
        let Some(pipeline) = self.pipeline.get() else {
            return 0;
        };
        let mut cache = self.bind_cache.borrow_mut();
        let group = cache.get_or_insert_with((reveal.clone(), emit.clone()), || {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("oit reactive"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(reveal),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(emit),
                    },
                ],
            })
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::particles::blend::blend_state;
    use og_render_data::FxBlend;

    #[test]
    fn marks_all_enables_rg_for_ordered_fx_without_changing_plain_blend() {
        let ordered = Some(blend_state(FxBlend::Ordered));
        let (s_plain, t_plain) = split(1 | MARKED, ordered);
        assert_eq!(s_plain, 1);
        assert_eq!(
            t_plain.expect("marked").write_mask,
            wgpu::ColorWrites::empty(),
            "non-MARKS_ALL One/OneMinusSrcAlpha draws (text/lines/sprites) must keep empty write_mask"
        );

        let (s_fx, t_fx) = split(1 | MARKED | MARKS_ALL, ordered);
        assert_eq!(s_fx, 1);
        assert_eq!(
            t_fx.expect("marked").write_mask,
            wgpu::ColorWrites::RED | wgpu::ColorWrites::GREEN
        );
    }
}
