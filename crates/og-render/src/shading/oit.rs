//! Order-independent transparency: the blended
//! surfaces of the main camera (transparent meshes of every material
//! family, skinned ones, alpha billboards and their drop shadows, and the
//! particles, effect meshes and strips of an ordered look: emissive,
//! medium or surface, og_render_data's `FxLook`) drawn in any order into
//! targets whose result does not depend on that order, then resolved over
//! the opaque scene before the multiplying and subtracting effects, the
//! sprites and the post chain. An effect's fragment keeps what it covers
//! (weighted as any surface's) apart from the light it adds (`oit.emit`,
//! added whole): the resolve dims that light by the transmittance in front
//! of it, so smoke in front of a fire hides it and a glow behind smoke
//! shows through it.
//!
//! - [`Transparency::Weighted`], the default: weighted blended OIT
//!   (McGuire and Bavoil, JCGT 2(2), 2013) with one exact layer (hybrid
//!   transparency: Maule, Comba, Torchelsen and Bastos, I3D 2013). A
//!   marking pass leaves each pixel's nearest depth of a fragment at least
//!   1/8 opaque in the arena (an `atomicMax` of the inverted depth bits,
//!   the same in any order); the OIT pass sends that fragment to a front
//!   target and every other one to the weighted tail, where it adds its
//!   premultiplied colour times a weight of its alpha and depth into a
//!   half-float accumulation target and multiplies its transmittance into
//!   a revealage target. The resolve composites the front exactly over the
//!   tail's weighted mean, so a billboard before glass keeps its colour;
//!   only the layers behind the nearest read as their mean. Chosen over
//!   moment-based OIT (Münstermann et al. 2018: two shading passes and
//!   32-bit float moments, whose blending is optional on the web, still
//!   approximate in front) and over k > 1 layers (k-buffers, stochastic
//!   layered alpha: ordered pixel access or 64-bit atomics, which WebGPU
//!   lacks). Weighted alone where the device writes no fragment storage.
//! - [`Transparency::LinkedList`], the high tier: every fragment is also
//!   kept in its pixel's own nodes in one storage arena (group 0 binding
//!   14, [`Arena`]), up to [`RenderDesc::transparency_layers`] a sample;
//!   MSAA packs the keys and budgets up to two fragments per layer so
//!   every layer can split across a shared triangle edge. Where the
//!   sample or storage budget is exceeded the entire pixel falls back;
//!   the unused front target accumulates cover and emission depths to
//!   distinguish light in front of smoke from light behind it. Otherwise
//!   the resolve sorts a pixel's nodes by depth (equal depths by a stable
//!   key of the draw and primitive) and composites them exactly. A pixel
//!   with more fragments than nodes is resolved whole from the weighted
//!   targets, which every fragment still reaches, and is counted
//!   ([`FrameStats::transparency_fallback_pixels`]): no fragment is ever
//!   dropped, and which pixels fall back does not depend on draw order,
//!   since no pixel's nodes are shared.
//!
//! The arena is sized against the device's actual limits (the smaller of
//! its largest storage binding and buffer, never a limit of its own
//! asking): the nodes per pixel are what was asked, as far as that fits
//! the scene's pixels; where not one node a pixel fits the frame draws
//! weighted. Fragment stores need not wait for the depth test, so the
//! resolve tests each node against the opaque depth of each MSAA sample,
//! and keeps it only for the samples it covered. Under TAA one minus the
//! revealage marks the reactive target (post/reactive.rs): transparent
//! surfaces have no depth or motion of their own, so the history is
//! trusted less under them.
//!
//! What stays as it was: additive billboards, multiplying and subtracting
//! effects (order-free, after the resolve), the distortion particles and
//! debris, lines, 2D sprites and text in their layer order, the UI, and
//! the secondary cameras, reflections and probe faces, which sort their
//! blended surfaces back to front. Transparent
//! surfaces still write no depth or velocity, so depth of field, motion
//! blur and contact shadows see the opaque scene behind them.

use crate::HdrPipeline;
pub use og_render_data::oit::*;
use std::cell::{Cell, RefCell};
use std::sync::{Arc, Mutex};

/// How the main camera's blended surfaces are composited
/// ([`RenderDesc::transparency`]); [`RenderInfo::transparency`] is what the
/// renderer resolved it to.
///
/// [`RenderDesc::transparency`]: crate::RenderDesc::transparency
/// [`RenderInfo::transparency`]: crate::RenderInfo::transparency
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Transparency {
    /// Weighted blended order-independent transparency: one pass, any
    /// order, approximate where layers of similar alpha overlap.
    #[default]
    Weighted,
    /// Per-pixel fragment lists, sorted and composited exactly up to
    /// [`crate::RenderDesc::transparency_layers`] layers per sample within
    /// the pixel's node budget. Weighted where the device cannot
    /// write storage from fragment shaders.
    LinkedList,
}

/// The nodes a pixel keeps by default in the linked-list mode.
pub const DEFAULT_TRANSPARENCY_LAYERS: u32 = 4;
/// The most nodes a pixel sorts (`oit_list.wgsl` `OIT_SORT_LIMIT`).
pub const MAX_TRANSPARENCY_LAYERS: u32 = 32;

/// What a pass draws its blended surfaces into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Oit {
    /// The weighted targets only (a device without fragment storage).
    Weighted,
    /// The weighted mode's hybrid: the weighted targets, the pixel's
    /// nearest layer kept exact in the front target, chosen by the depth
    /// [`Oit::Mark`] left in the arena (`oit_arena.wgsl` `oit_hybrid`).
    Front,
    /// The front layer's marking pass before [`Oit::Front`]: no colour
    /// targets, each fragment's depth into its pixel's arena word.
    Mark,
    /// The weighted targets and the linked lists' arena.
    List,
}

impl Oit {
    /// Whether its passes bind the arena (the frame group's binding 14).
    pub fn arena(self) -> bool {
        self != Oit::Weighted
    }
}

/// The accumulation target: premultiplied colour and alpha times weight.
pub(crate) const ACCUM_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The revealage target: the product of the tail fragments'
/// transmittance (r) and of the front layer's (g).
pub(crate) const REVEAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
/// The front layer: its premultiplied colour and alpha, added (one
/// fragment, or the coplanar ones that share the front), and the light
/// effects add in front of it. Lists use this target for depth sums.
pub(crate) const FRONT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The light effects add behind the front layer (rgb, added unweighted).
pub(crate) const EMIT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

const RESOLVE_WGSL: &str = wgsl!("oit_resolve.wgsl");
const LIST_WGSL: &str = wgsl!("oit_list.wgsl");

/// The fragment entry of `fs` drawing into `mode`'s targets: `fs_oit`,
/// `fs_oit_front`, `fs_oit_mark`, `fs_oit_list` (every participant module
/// defines them beside `fs`).
pub(crate) fn fragment_entry(fs: &str, mode: Oit) -> String {
    match mode {
        Oit::Weighted => format!("{fs}_oit"),
        Oit::Front => format!("{fs}_oit_front"),
        Oit::Mark => format!("{fs}_oit_mark"),
        Oit::List => format!("{fs}_oit_list"),
    }
}

/// The four targets an OIT pass draws: the tail's colour and alpha
/// added, the revealages multiplied by each fragment's transmittance, the
/// front layer added, the effects' light added.
pub(crate) fn targets() -> [Option<wgpu::ColorTargetState>; 4] {
    let add = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    let reveal = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::OneMinusSrc,
        operation: wgpu::BlendOperation::Add,
    };
    [
        Some(wgpu::ColorTargetState {
            format: ACCUM_FORMAT,
            blend: Some(wgpu::BlendState {
                color: add,
                alpha: add,
            }),
            write_mask: wgpu::ColorWrites::ALL,
        }),
        Some(wgpu::ColorTargetState {
            format: REVEAL_FORMAT,
            blend: Some(wgpu::BlendState {
                color: reveal,
                alpha: reveal,
            }),
            write_mask: wgpu::ColorWrites::RED | wgpu::ColorWrites::GREEN,
        }),
        Some(wgpu::ColorTargetState {
            format: FRONT_FORMAT,
            blend: Some(wgpu::BlendState {
                color: add,
                alpha: add,
            }),
            write_mask: wgpu::ColorWrites::ALL,
        }),
        Some(wgpu::ColorTargetState {
            format: EMIT_FORMAT,
            blend: Some(wgpu::BlendState {
                color: add,
                alpha: add,
            }),
            write_mask: wgpu::ColorWrites::COLOR,
        }),
    ]
}

/// Owned descriptor for the OIT variant of a blended HDR pipeline `p` (its
/// module, vertex state, culling and depth test): the fragment entry of
/// `mode`, the OIT targets, no depth write and no alpha to coverage.
pub(crate) fn pipeline_desc(
    constants: &[(&str, f64)],
    front: wgpu::FrontFace,
    p: HdrPipeline,
    mode: Oit,
) -> crate::deferred::OwnedRenderPipelineDesc {
    use std::borrow::Cow;
    // Only the linked lists read the vertex stages' OIT key (oit.wgsl).
    let mut constants = constants.to_vec();
    if mode == Oit::List {
        constants.push(("OIT_KEY", 1.0));
        if p.samples > 1 {
            constants.push(("OIT_MSAA", 1.0));
        }
    }
    let overrides: Vec<(Cow<'static, str>, f64)> = constants
        .iter()
        .map(|&(k, v)| (Cow::Owned(k.to_string()), v))
        .collect();
    let fs = fragment_entry(p.fs, mode);
    crate::deferred::note(|| format!("{} (oit) {}/{fs} {constants:?}", p.label, p.vs));
    let targets = if mode == Oit::Mark {
        Vec::new()
    } else {
        targets().to_vec()
    };
    crate::deferred::OwnedRenderPipelineDesc {
        label: Cow::Owned(format!("{} (oit)", p.label)),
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
            format: crate::DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(p.depth_compare),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: p.samples,
            ..Default::default()
        },
        fragment: Some(crate::deferred::OwnedFragmentState {
            module: p.module.clone(),
            entry_point: Cow::Owned(fs),
            overrides,
            targets,
        }),
        multiview_mask: None,
    }
}

/// The arena's binding in the linked-list frame group (oit_arena.wgsl):
/// past the frame group's own (`frame.wgsl`, bindings 0 to 13), as the
/// bind group appends it (frame_binds.rs).
pub(crate) const ARENA_BINDING: u32 = 14;

/// The arena's entry in the linked-list frame group ([`ARENA_BINDING`]).
pub(crate) fn arena_layout_entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: ARENA_BINDING,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: false },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

/// Whether the device can keep the linked lists: storage written from
/// fragment shaders, and room for the arena beside the seven storage
/// buffers a skinned lit pipeline binds (the light tables, the light
/// volumes, the LTC table, the decals and the palette).
pub(crate) fn supports_lists(flags: wgpu::DownlevelFlags, limits: &wgpu::Limits) -> bool {
    // The lists ride on the weighted targets (independent blending) and
    // read `sample_mask`, which compatibility mode refuses with it. An
    // effect's list fragment reads 14 interpolants, the sample mask and
    // its facing: 16 inter-stage variables.
    flags.contains(
        wgpu::DownlevelFlags::FRAGMENT_WRITABLE_STORAGE | wgpu::DownlevelFlags::INDEPENDENT_BLEND,
    ) && limits.max_storage_buffers_in_fragment_stage >= 8
        && limits.max_inter_stage_shader_variables >= 16
}

/// The bytes the device lets one arena take: the smaller of its largest
/// storage binding and its largest buffer.
pub(crate) fn arena_budget(limits: &wgpu::Limits) -> u64 {
    limits
        .max_storage_buffer_binding_size
        .min(limits.max_buffer_size)
}

/// `oit_arena.wgsl`'s layout: six header words, a fragment count per
/// pixel, then each pixel's nodes of five words (four with MSAA), then
/// with glass a depth per pixel.
const HEADER_BYTES: u64 = 24;
/// The header's overflow count and, after it, the pass's part.
const OVERFLOW_AT: u64 = 16;
const PART_AT: u64 = 20;
/// Where a particle view holds how near the glass stands.
const VIEW_NEAR_AT: u64 =
    std::mem::offset_of!(crate::particles_gpu::ParticleViewGpu, cam_right) as u64 + 12;
const COUNT_BYTES: u64 = 4;
const NODE_BYTES: u64 = 20;
const MSAA_NODE_BYTES: u64 = 16;

/// An arena's shape: the pass's size and the nodes each pixel keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ArenaSize {
    pub width: u32,
    pub height: u32,
    /// Sort limit per sample, independent of split coverage.
    pub nodes_per_pixel: u32,
    capacity: u32,
    /// Whether it keeps each pixel's glass depth ([`Arena::part`]).
    glass: bool,
    pub bytes: u64,
}

/// The passes round the transmissive surfaces, which refract a copy of the
/// scene (`oit_arena.wgsl` `OIT_GLASS`, `OIT_BEHIND`, `OIT_BEFORE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GlassPart {
    /// The surfaces mark their nearest depth.
    Mark,
    /// The blended fragments behind it, before the copy.
    Behind,
    /// The rest, over it.
    Before,
}

impl ArenaSize {
    /// `requested` nodes a pixel (0: [`DEFAULT_TRANSPARENCY_LAYERS`], at
    /// most [`MAX_TRANSPARENCY_LAYERS`]) as far as `max_bytes` holds them
    /// for every pixel of `width` x `height`; `None` where not one does
    /// (the frame draws weighted). Every pixel gets the same number of its
    /// own, so no order of fragments lets one pixel take another's.
    pub fn new(
        width: u32,
        height: u32,
        requested: u32,
        max_bytes: u64,
        msaa: bool,
    ) -> Option<Self> {
        let pixels = u64::from(width) * u64::from(height);
        if pixels == 0 {
            return None;
        }
        // Word indices are u32 in the shaders.
        let max_bytes = max_bytes.min(u64::from(u32::MAX) * 4);
        let per_pixel = max_bytes.checked_sub(HEADER_BYTES)? / pixels;
        let node_bytes = if msaa { MSAA_NODE_BYTES } else { NODE_BYTES };
        let fit = per_pixel.checked_sub(COUNT_BYTES)? / node_bytes;
        let requested = match requested {
            0 => DEFAULT_TRANSPARENCY_LAYERS,
            n => n,
        }
        .min(MAX_TRANSPARENCY_LAYERS);
        let nodes_per_pixel = u64::from(requested).min(fit) as u32;
        // Buy split coverage only after the requested sample depth fits.
        // At most 64 fragments, within oit_msaa_slot's seven-bit count.
        let target = if msaa {
            2 * nodes_per_pixel
        } else {
            nodes_per_pixel
        };
        let capacity = u64::from(target).min(fit) as u32;
        (nodes_per_pixel > 0).then(|| ArenaSize {
            width,
            height,
            nodes_per_pixel,
            capacity,
            glass: false,
            bytes: HEADER_BYTES + pixels * (COUNT_BYTES + node_bytes * u64::from(capacity)),
        })
    }

    /// The weighted mode's front layer (`oit_arena.wgsl` `oit_front_mark`):
    /// the header and one word a pixel, in the place of the counts; `None`
    /// where `max_bytes` cannot hold it.
    pub fn front(width: u32, height: u32, max_bytes: u64) -> Option<Self> {
        let pixels = u64::from(width) * u64::from(height);
        let bytes = HEADER_BYTES + pixels * COUNT_BYTES;
        (pixels > 0 && bytes <= max_bytes.min(u64::from(u32::MAX) * 4)).then_some(ArenaSize {
            width,
            height,
            nodes_per_pixel: 0,
            capacity: 0,
            glass: false,
            bytes,
        })
    }

    /// The same with a glass depth a pixel, where `max_bytes` holds it.
    pub fn with_glass(self, max_bytes: u64) -> Self {
        let bytes = self.bytes + u64::from(self.width) * u64::from(self.height) * COUNT_BYTES;
        if self.glass || bytes > max_bytes.min(u64::from(u32::MAX) * 4) {
            return self;
        }
        ArenaSize {
            glass: true,
            bytes,
            ..self
        }
    }

    /// Where the glass depths lie (byte offset, size).
    fn glass_words(self) -> Option<(u64, u64)> {
        let size = u64::from(self.width) * u64::from(self.height) * COUNT_BYTES;
        self.glass.then(|| (self.bytes - size, size))
    }

    /// Width, height, sample limit (low) and pixel capacity (high), the
    /// glass depths' first word, then what each pass clears: the
    /// overflowing pixels' count and the pass's part.
    pub fn header(self) -> [u32; 6] {
        let limits = self.nodes_per_pixel | (self.capacity << 16);
        let glass = self.glass_words().map_or(0, |(at, _)| (at / 4) as u32);
        [self.width, self.height, limits, glass, 0, 0]
    }

    /// What is cleared before an OIT pass (byte offset, size): the overflow
    /// count, the part and every pixel's fragment count; the nodes are
    /// overwritten as they are taken.
    pub fn cleared(self) -> (u64, u64) {
        let pixels = u64::from(self.width) * u64::from(self.height);
        (
            OVERFLOW_AT,
            HEADER_BYTES - OVERFLOW_AT + pixels * COUNT_BYTES,
        )
    }
}

/// The linked lists' arena: one storage buffer of [`ArenaSize`], and the
/// readbacks of its overflow count (a frame or two after the frame). The
/// readbacks are behind cells: the main pass, which holds the renderer
/// shared, queues the copy.
pub(crate) struct Arena {
    pub buffer: wgpu::Buffer,
    pub size: ArenaSize,
    /// [`GlassPart`]'s numbers, copied into the header between passes, then
    /// how near the glass stands ([`Arena::stand_behind`]).
    parts: wgpu::Buffer,
    readbacks: RefCell<Vec<Readback>>,
    /// The newest overflow count read back, with its frame.
    latest: Cell<Option<(u64, u32)>>,
}

struct Readback {
    buffer: wgpu::Buffer,
    mapped: Arc<Mutex<Option<bool>>>,
    /// The frame copied into it, until it is read.
    frame: Option<u64>,
    /// Copied into this frame, not yet mapped.
    unmapped: bool,
}

impl Arena {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, size: ArenaSize) -> Arena {
        let buffer = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("oit arena"),
                size: size.bytes,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            },
        );
        crate::traffic::write_buffer(queue, &buffer, 0, bytemuck::cast_slice(&size.header()));
        let readbacks = (0..3)
            .map(|_| Readback {
                buffer: crate::traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some("oit overflow readback"),
                        size: 4,
                        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                        mapped_at_creation: false,
                    },
                ),
                mapped: Arc::new(Mutex::new(None)),
                frame: None,
                unmapped: false,
            })
            .collect();
        let parts = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("oit parts"),
                size: 16,
                usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        crate::traffic::write_buffer(queue, &parts, 0, bytemuck::cast_slice(&[1_u32, 2, 3]));
        Arena {
            buffer,
            size,
            parts,
            readbacks: RefCell::new(readbacks),
            latest: Cell::new(None),
        }
    }

    /// Clears the counts before a frame's OIT pass.
    pub fn clear(&self, encoder: &mut crate::Encoder) {
        let (offset, size) = self.size.cleared();
        encoder.clear_buffer(&self.buffer, offset, Some(size));
    }

    /// Whether it can draw the glass's two parts.
    pub fn glass(&self) -> bool {
        self.size.glass
    }

    /// Begins a part of the glass's; [`Arena::clear`] ends them.
    pub fn part(&self, encoder: &mut crate::Encoder, part: GlassPart) {
        let (offset, size) = self.size.glass_words().expect("an arena with glass");
        if part != GlassPart::Behind {
            self.clear(encoder);
        }
        if part == GlassPart::Mark {
            encoder.clear_buffer(&self.buffer, offset, Some(size));
        }
        let number = match part {
            GlassPart::Mark => 0,
            GlassPart::Behind => 4,
            GlassPart::Before => 8,
        };
        encoder.copy_buffer_to_buffer(&self.parts, number, &self.buffer, PART_AT, 4);
    }

    /// Tells the particles drawn from `view` that the pass keeps what stands
    /// behind glass `near` metres off (`ParticleView` `cam_right.w`), until
    /// [`Arena::stand_anywhere`].
    pub fn stand_behind(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut crate::Encoder,
        view: &wgpu::Buffer,
        near: f32,
    ) {
        crate::traffic::write_buffer(queue, &self.parts, 12, bytemuck::bytes_of(&near));
        encoder.copy_buffer_to_buffer(&self.parts, 12, view, VIEW_NEAR_AT, 4);
    }

    pub fn stand_anywhere(&self, encoder: &mut crate::Encoder, view: &wgpu::Buffer) {
        encoder.clear_buffer(view, VIEW_NEAR_AT, Some(4));
    }

    /// After the OIT pass: copies the overflow count of `frame` into a free
    /// readback (none free: this frame's is not read).
    pub fn copy_count(&self, encoder: &mut crate::Encoder, frame: u64) {
        let mut readbacks = self.readbacks.borrow_mut();
        if let Some(r) = readbacks.iter_mut().find(|r| r.frame.is_none()) {
            encoder.copy_buffer_to_buffer(&self.buffer, OVERFLOW_AT, &r.buffer, 0, 4);
            r.frame = Some(frame);
            r.unmapped = true;
        }
    }

    /// After the frame's submit: maps what `copy_count` copied.
    pub fn after_submit(&self) {
        for r in self.readbacks.borrow_mut().iter_mut() {
            if std::mem::take(&mut r.unmapped) {
                let mapped = r.mapped.clone();
                crate::traffic::map_async(
                    &r.buffer.slice(..),
                    wgpu::MapMode::Read,
                    move |result| {
                        *mapped.lock().unwrap_or_else(|e| e.into_inner()) = Some(result.is_ok());
                    },
                );
            }
        }
    }

    /// Reads the readbacks that have landed; answers the newest count read
    /// back, with its frame.
    pub fn poll(&self) -> Option<(u64, u32)> {
        for r in self.readbacks.borrow_mut().iter_mut() {
            let Some(frame) = r.frame.filter(|_| !r.unmapped) else {
                continue;
            };
            let done = r.mapped.lock().unwrap_or_else(|e| e.into_inner()).take();
            match done {
                None => continue,
                Some(true) => {
                    let count = r
                        .buffer
                        .slice(..)
                        .get_mapped_range()
                        .ok()
                        .map(|data| u32::from_le_bytes([data[0], data[1], data[2], data[3]]));
                    r.buffer.unmap();
                    if let Some(count) = count
                        && self.latest.get().is_none_or(|(f, _)| f < frame)
                    {
                        self.latest.set(Some((frame, count)));
                    }
                }
                Some(false) => {}
            }
            r.frame = None;
        }
        self.latest.get()
    }
}

/// The linked lists' arena as the last frame left it
/// ([`crate::Renderer::read_transparency_counts`]): its shape, the pixels
/// it counted as overflowing, and each pixel's fragment count (rows top to
/// bottom), every fragment the pixel's blended surfaces stored or tried to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransparencyCounts {
    pub width: u32,
    pub height: u32,
    /// The layers a sample can sort. With MSAA, split coverage can use
    /// more fragments than this without overflowing the pixel.
    pub layers: u32,
    pub overflow_pixels: u32,
    pub counts: Vec<u32>,
}

impl Arena {
    /// Reads the header and the counts back (blocking).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_counts(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<TransparencyCounts, String> {
        let pixels = u64::from(self.size.width) * u64::from(self.size.height);
        let bytes = HEADER_BYTES + pixels * COUNT_BYTES;
        let buffer = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("oit counts readback"),
                size: bytes,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            },
        );
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(&self.buffer, 0, &buffer, 0, bytes);
        queue.submit(Some(encoder.finish()));
        let slice = buffer.slice(..);
        let mapped = std::sync::Arc::new(std::sync::Mutex::new(None));
        let mapped_cb = mapped.clone();
        crate::traffic::map_async(&slice, wgpu::MapMode::Read, move |res| {
            *mapped_cb.lock().unwrap_or_else(|e| e.into_inner()) = Some(res);
        });
        crate::traffic::poll(device, wgpu::PollType::wait_indefinitely())
            .map_err(|e| format!("reading the oit counts back: {e}"))?;
        mapped
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .ok_or_else(|| "reading the oit counts back: map callback did not fire".to_string())?
            .map_err(|e| format!("reading the oit counts back: {e}"))?;
        let words: Vec<u32> = {
            let data = slice
                .get_mapped_range()
                .map_err(|e| format!("reading the oit counts back: {e:?}"))?;
            bytemuck::cast_slice(&data).to_vec()
        };
        buffer.unmap();
        Ok(TransparencyCounts {
            width: words[0],
            height: words[1],
            layers: words[2] & 0xffff,
            overflow_pixels: words[4],
            // oit_msaa_slot tags packed counts; the low seven bits hold
            // the fragment count. Overflow and single-sample counts are plain.
            counts: words[6..]
                .iter()
                .map(|&n| if n >= 0x8000_0000 { n & 127 } else { n })
                .collect(),
        })
    }
}

/// Particle draw variant in the OIT pass (particle_draw.wgsl and its stages).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ParticleOit {
    Billboard,
    Trail,
    Mesh,
}

/// What an OIT pipeline draws (with its pass mode and samples, its key in
/// [`OitState::pipelines`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Source {
    /// A blended mesh of a lit module: which, its faces, skinned. The
    /// effect shader is a feature of the built-in module's variants
    /// (pipeline_features.rs); the others always carry it.
    Lit(LitModule, crate::Faces, bool),
    /// A lightmapped blended mesh: its family and faces (the effect shader
    /// as in `Lit`).
    Lightmap(crate::lightmap::Family, crate::Faces),
    /// Alpha billboards and their drop shadows (sprite.wgsl `fs`).
    Sprite,
    /// Billboards' text (sprite.wgsl `fs_msdf`).
    Msdf,
    /// Strips of an ordered look from their vertices (ribbon.wgsl `vs`).
    Ribbon(crate::ribbons::StripLook),
    /// The same with an effect material shader hook.
    RibbonHook(crate::ribbons::StripLook, usize),
    /// Strips of an ordered look from their points (ribbon.wgsl `vs_strip`).
    Strip(crate::ribbons::StripLook),
    /// The same with an effect material shader hook.
    StripHook(crate::ribbons::StripLook, usize),
    /// Particle systems of an ordered look (billboards, trails, meshes):
    /// kind, `double_sided` (for meshes), optional effect hook shader index.
    Particles(ParticleOit, bool, Option<usize>),
    /// Instanced effect meshes of an ordered look.
    EffectMesh(crate::particles::effect_mesh::Kind),
}

/// The lit module a blended mesh draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum LitModule {
    Standard,
    Array,
    Physical,
    /// A material shader's standard module.
    Shader(usize),
    /// A material shader's physical module.
    PhysicalShader(usize),
}

pub(crate) type OitResolveKey = (
    wgpu::BindGroupLayout,
    [wgpu::TextureView; 4],
    Option<(wgpu::TextureView, wgpu::Buffer)>,
);

/// The order-independent passes' state: the resolved mode, the frame
/// group layout with the arena (linked lists), the arena, the resolve
/// and the participants' OIT pipelines, made at first use.
pub(crate) struct OitState {
    /// What the renderer resolved [`crate::RenderDesc::transparency`] to.
    pub mode: Transparency,
    /// The nodes a pixel asks for ([`crate::RenderDesc::transparency_layers`]).
    pub layers: u32,
    /// The device's arena budget ([`arena_budget`]).
    pub budget: u64,
    /// The frame group with binding 14, the arena (the linked lists, and
    /// the weighted mode's front layer), where the device writes storage
    /// from fragment shaders.
    pub frame_list_layout: Option<wgpu::BindGroupLayout>,
    pub arena: Option<Arena>,
    pub resolver: Resolver,
    /// Cached resolve bind group reused across frames until targets/arena/layout change.
    pub resolve_cache: std::cell::RefCell<crate::gpu::bind_cache::SingleBindCache<OitResolveKey>>,
    /// Made on the compile workers natively, as the variant for a frame's
    /// features and the full one (pipeline_features.rs).
    pub pipelines: std::collections::HashMap<
        (Source, Oit, u32),
        crate::pipeline_features::Variants<crate::deferred::Deferred<wgpu::RenderPipeline>>,
    >,
    layouts: std::collections::HashMap<(&'static str, bool), wgpu::PipelineLayout>,
}

impl Source {
    /// Whether this OIT source compiles a per-scene material/effect shader hook.
    pub(crate) fn is_hooked(self) -> bool {
        matches!(
            self,
            Source::Lit(LitModule::Shader(_) | LitModule::PhysicalShader(_), _, _)
                | Source::Lightmap(crate::lightmap::Family::Shader(_), _)
                | Source::RibbonHook(_, _)
                | Source::StripHook(_, _)
                | Source::Particles(_, _, Some(_))
                | Source::EffectMesh(crate::particles::effect_mesh::Kind { hook: Some(_), .. })
        )
    }
}

impl OitState {
    /// Drops cached OIT pipelines whose shader modules came from per-scene hooks.
    pub(crate) fn clear_hooked(&mut self) {
        self.pipelines.retain(|(src, _, _), _| !src.is_hooked());
    }

    /// `requested` on a device with `flags` and `limits`: the linked lists
    /// only where it can keep them ([`supports_lists`]).
    pub fn new(
        device: &wgpu::Device,
        requested: Transparency,
        layers: u32,
        flags: wgpu::DownlevelFlags,
        limits: &wgpu::Limits,
        frame_entries: &[wgpu::BindGroupLayoutEntry],
    ) -> OitState {
        let mode = match requested {
            Transparency::LinkedList if supports_lists(flags, limits) => Transparency::LinkedList,
            _ => Transparency::Weighted,
        };
        let frame_list_layout = supports_lists(flags, limits).then(|| {
            let mut entries = frame_entries.to_vec();
            entries.push(arena_layout_entry());
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("frame (oit arena)"),
                entries: &entries,
            })
        });
        OitState {
            mode,
            layers,
            budget: arena_budget(limits),
            frame_list_layout,
            arena: None,
            resolver: Resolver::default(),
            resolve_cache: Default::default(),
            pipelines: Default::default(),
            layouts: Default::default(),
        }
    }

    /// The pass mode of a frame drawn at `width` x `height`: the linked
    /// lists while an arena of at least one node a pixel fits, the
    /// weighted mode with its front layer while one word a pixel fits
    /// (the arena made or made again here at that size), else weighted
    /// alone (no arena: the device writes no storage from fragments).
    /// Computes the OIT mode for `(width, height, samples)` without allocating
    /// the arena, so pre-cull pipeline warming does not allocate GPU memory when
    /// all blended draws are culled.
    pub fn planned_mode(&self, width: u32, height: u32, samples: u32) -> Oit {
        self.plan_arena(width, height, samples)
            .map_or(Oit::Weighted, |(_, mode)| mode)
    }

    /// The layers the linked lists of such a frame sort: the arena's, or those
    /// of the one it would make.
    pub fn list_layers(&self, width: u32, height: u32, samples: u32) -> u32 {
        let made = self.arena.as_ref().map(|a| a.size);
        (made.or_else(|| Some(self.plan_arena(width, height, samples)?.0)))
            .map_or(DEFAULT_TRANSPARENCY_LAYERS, |size| size.nodes_per_pixel)
    }

    fn plan_arena(&self, width: u32, height: u32, samples: u32) -> Option<(ArenaSize, Oit)> {
        self.frame_list_layout.as_ref()?;
        let list = (self.mode == Transparency::LinkedList)
            .then(|| ArenaSize::new(width, height, self.layers, self.budget, samples > 1))
            .flatten();
        match list {
            Some(size) => Some((size, Oit::List)),
            None => ArenaSize::front(width, height, self.budget).map(|size| (size, Oit::Front)),
        }
    }

    /// The same with the arena made; `glass`: a drawn surface refracts the
    /// scene, so the arena keeps its depth (once made with it, always).
    pub fn frame_mode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        samples: u32,
        glass: bool,
    ) -> Oit {
        let Some((mut size, mode)) = self.plan_arena(width, height, samples) else {
            self.arena = None;
            return Oit::Weighted;
        };
        if glass || self.arena.as_ref().is_some_and(Arena::glass) {
            size = size.with_glass(self.budget);
        }
        if self.arena.as_ref().is_none_or(|a| a.size != size) {
            self.arena = Some(Arena::new(device, queue, size));
        }
        mode
    }

    /// The pipeline layout `name` of an OIT pass in `mode`: group 0 the
    /// frame group (with the arena for the linked lists), then `rest`.
    pub fn layout(
        &mut self,
        device: &wgpu::Device,
        name: &'static str,
        mode: Oit,
        frame: &wgpu::BindGroupLayout,
        rest: &[&wgpu::BindGroupLayout],
    ) -> &wgpu::PipelineLayout {
        let list = mode.arena();
        let frame = match (&self.frame_list_layout, list) {
            (Some(l), true) => l,
            _ => frame,
        };
        self.layouts.entry((name, list)).or_insert_with(|| {
            let groups: Vec<_> = std::iter::once(Some(frame))
                .chain(rest.iter().map(|l| Some(*l)))
                .collect();
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(name),
                bind_group_layouts: &groups,
                immediate_size: 0,
            })
        })
    }

    /// The arena's bytes (GPU memory).
    pub fn bytes(&self) -> u64 {
        self.arena.as_ref().map_or(0, |a| a.size.bytes)
    }
}

/// The resolve's module: the full-screen triangle, the targets it reads
/// (multisampled with `msaa`, per sample) and, with `list_limit`, the arena
/// and the depth, then `oit_resolve.wgsl` (and `oit_list.wgsl` specialized to
/// `OIT_SORT_LIMIT = limit` so the per-pixel sort array stays in registers).
pub(crate) fn resolve_source(msaa: bool, list_limit: Option<u32>) -> String {
    let fullscreen = crate::post::FULLSCREEN_WGSL;
    let list = list_limit.is_some();
    let (texture, sample) = if msaa {
        ("texture_multisampled_2d<f32>", "i32(s)")
    } else {
        ("texture_2d<f32>", "0")
    };
    let mut s = format!(
        "{fullscreen}
const OIT_LIST: bool = {list};
const OIT_MSAA: bool = {msaa};
@group(0) @binding(0) var oit_accum: {texture};
@group(0) @binding(1) var oit_reveal: {texture};
@group(0) @binding(2) var oit_front: {texture};
@group(0) @binding(3) var oit_emit: {texture};
fn oit_accum_at(p: vec2<i32>, s: u32) -> vec4<f32> {{ return textureLoad(oit_accum, p, {sample}); }}
fn oit_reveal_at(p: vec2<i32>, s: u32) -> vec2<f32> {{ return textureLoad(oit_reveal, p, {sample}).rg; }}
fn oit_front_at(p: vec2<i32>, s: u32) -> vec4<f32> {{ return textureLoad(oit_front, p, {sample}); }}
fn oit_emit_at(p: vec2<i32>, s: u32) -> vec3<f32> {{ return textureLoad(oit_emit, p, {sample}).rgb; }}
"
    );
    if let Some(limit) = list_limit {
        let limit = limit.clamp(1, MAX_TRANSPARENCY_LAYERS);
        let list_wgsl =
            og_gpu::shader_composer::compose(&og_gpu::shader_composer::ShaderComposeRequest {
                source: LIST_WGSL,
                consts: &[(
                    "OIT_SORT_LIMIT",
                    og_gpu::shader_composer::ConstValue::U32(limit),
                )],
                ..og_gpu::shader_composer::ShaderComposeRequest::new(LIST_WGSL)
            })
            .expect("valid oit_list.wgsl composition");
        // The depth as an unfilterable float texture: compatibility mode
        // loads no texture_depth_2d.
        let depth = if msaa {
            "texture_multisampled_2d<f32>"
        } else {
            "texture_2d<f32>"
        };
        s.push_str(&format!(
            "@group(0) @binding(4) var oit_depth: {depth};
@group(0) @binding(5) var<storage, read> oit_nodes: array<u32>;
fn oit_depth_at(p: vec2<i32>, s: u32) -> f32 {{ return textureLoad(oit_depth, p, {sample}).r; }}
{list_wgsl}"
        ));
    } else {
        s.push_str("fn oit_exact(p: vec2<i32>, s: u32) -> vec4<f32> { return vec4<f32>(-1.0); }\n");
    }
    s.push_str(RESOLVE_WGSL);
    s.push_str(if msaa {
        "@fragment
fn fs_resolve(@builtin(position) pos: vec4<f32>, @builtin(sample_index) s: u32) -> @location(0) vec4<f32> {
  return oit_resolve(vec2<i32>(pos.xy), s);
}
@fragment
fn fs_resolve_share(@builtin(position) pos: vec4<f32>, @builtin(sample_index) s: u32) -> @location(0) vec4<f32> {
  let c = oit_resolve(vec2<i32>(pos.xy), s);
  return vec4<f32>(0.0, 0.0, 0.0, tone_share(c.rgb, c.a));
}
@fragment
fn fs_resolve_clear(@builtin(position) pos: vec4<f32>, @builtin(sample_index) s: u32) -> @location(0) vec4<f32> {
  return vec4<f32>(0.0, 0.0, 0.0, min(4.0 * oit_resolve(vec2<i32>(pos.xy), s).a, 1.0));
}
"
    } else {
        "@fragment
fn fs_resolve(@builtin(position) pos: vec4<f32>) -> Resolved {
  let p = vec2<i32>(pos.xy);
  let c = oit_resolve(p, 0u);
  let emit = max(oit_emit_at(p, 0u), vec3<f32>(0.0));
  let emit_luma = max(luma(emit), select(0.0, luma(max(c.rgb, vec3<f32>(0.0))), c.a <= 1e-4));
  return Resolved(c, vec4<f32>(c.a, emit_luma, 0.0, 0.0));
}
@fragment
fn fs_resolve_share(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
  let c = oit_resolve(vec2<i32>(pos.xy), 0u);
  return vec4<f32>(0.0, 0.0, 0.0, tone_share(c.rgb, c.a));
}
@fragment
fn fs_resolve_clear(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
  return vec4<f32>(0.0, 0.0, 0.0, min(4.0 * oit_resolve(vec2<i32>(pos.xy), 0u).a, 1.0));
}
"
    });
    s
}

/// What the resolve's second draw moves the HDR target's alpha towards 1 by
/// ([`TONE_SHARE`](crate::particles::blend::TONE_SHARE)).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Share {
    /// The tone-mapped share, over a scene part of which keeps its authored
    /// colour.
    Tone,
    /// Its cover, whole from a quarter on, over a scene whose alpha holds the
    /// sun's reach (lighting.wgsl `sunlit_alpha`): no dots are printed on a
    /// window for the dark room behind it.
    Clear,
}

/// A resolve pipeline's samples, specialized list limit and the share it
/// draws (`None`: the colour).
type ResolveKey = (u32, Option<u32>, Option<Share>);

/// The resolve's pipelines, made at first use; at `1 | MARKED`
/// (post/reactive.rs) with the reactive target beside the HDR one, where it
/// marks its surfaces' coverage.
#[derive(Default)]
pub(crate) struct Resolver {
    pipelines: std::collections::HashMap<
        ResolveKey,
        (
            wgpu::BindGroupLayout,
            crate::deferred::Deferred<wgpu::RenderPipeline>,
        ),
    >,
}

impl Resolver {
    /// The resolve's layout and pipeline into the HDR target at `samples`.
    pub fn ensure(
        &mut self,
        device: &wgpu::Device,
        samples: u32,
        list_limit: Option<u32>,
        share: Option<Share>,
    ) {
        use crate::deferred::{Deferred, OwnedFragmentState, OwnedRenderPipelineDesc, Start};
        let list_limit = list_limit.map(|n| n.clamp(1, MAX_TRANSPARENCY_LAYERS));
        self.pipelines
            .entry((samples, list_limit, share))
            .or_insert_with(|| {
                use crate::particles::blend::{TONE_SHARE, blend_state};
                use crate::post::reactive::MARKED;
                let (samples, marked) = (samples & !MARKED, samples & MARKED != 0);
                let msaa = samples > 1;
                let list = list_limit.is_some();
                let texture = |binding| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: msaa,
                    },
                    count: None,
                };
                let mut entries = vec![texture(0), texture(1), texture(2), texture(3)];
                if list {
                    entries.push(wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: msaa,
                        },
                        count: None,
                    });
                    entries.push(wgpu::BindGroupLayoutEntry {
                        binding: 5,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage { read_only: true },
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    });
                }
                let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("oit resolve"),
                    entries: &entries,
                });
                let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("oit resolve"),
                    bind_group_layouts: &[Some(&layout)],
                    immediate_size: 0,
                });
                let module = crate::shader(device, "oit resolve", resolve_source(msaa, list_limit));
                let pipeline = Deferred::from_render_desc(
                    device,
                    OwnedRenderPipelineDesc {
                        label: "oit resolve".into(),
                        layout: Some(pl),
                        vertex_module: module.clone(),
                        vertex_entry: "vs".into(),
                        vertex_overrides: Vec::new(),
                        vertex_buffers: Vec::new(),
                        primitive: Default::default(),
                        // Weighted/Front resolve never binds `depth` as a sampled
                        // texture, so it draws directly inside `main (after oit)`
                        // instead of spilling and reloading the MSAA HDR target.
                        depth_stencil: (!list).then_some(wgpu::DepthStencilState {
                            format: crate::DEPTH_FORMAT,
                            depth_write_enabled: Some(false),
                            depth_compare: Some(wgpu::CompareFunction::Always),
                            stencil: wgpu::StencilState::default(),
                            bias: wgpu::DepthBiasState::default(),
                        }),
                        multisample: wgpu::MultisampleState {
                            count: samples,
                            ..Default::default()
                        },
                        fragment: Some(OwnedFragmentState {
                            module,
                            entry_point: match share {
                                Some(Share::Tone) => "fs_resolve_share",
                                Some(Share::Clear) => "fs_resolve_clear",
                                None => "fs_resolve",
                            }
                            .into(),
                            overrides: Vec::new(),
                            // Premultiplied over the scene; the HDR alpha (the
                            // tone-mapped share) is the share's own draw.
                            // Marked: the coverage into the reactive target.
                            targets: [
                                Some(wgpu::ColorTargetState {
                                    format: crate::HDR_FORMAT,
                                    blend: Some(if share.is_some() {
                                        TONE_SHARE
                                    } else {
                                        blend_state(crate::FxBlend::Ordered)
                                    }),
                                    write_mask: wgpu::ColorWrites::ALL,
                                }),
                                marked.then(|| {
                                    crate::post::reactive::marked_as(if share.is_some() {
                                        wgpu::ColorWrites::empty()
                                    } else {
                                        wgpu::ColorWrites::RED | wgpu::ColorWrites::GREEN
                                    })
                                }),
                            ][..1 + usize::from(marked)]
                                .to_vec(),
                        }),
                        multiview_mask: None,
                    },
                );
                (layout, pipeline)
            })
            .1
            .start();
    }

    /// The pipeline [`Resolver::ensure`] made.
    pub fn get(
        &self,
        samples: u32,
        list_limit: Option<u32>,
        share: Option<Share>,
    ) -> Option<(&wgpu::BindGroupLayout, &wgpu::RenderPipeline)> {
        let list_limit = list_limit.map(|n| n.clamp(1, MAX_TRANSPARENCY_LAYERS));
        let (layout, pipeline) = self.pipelines.get(&(samples, list_limit, share))?;
        Some((layout, pipeline.get()?))
    }
}

/// The weighted blend's difference between two orders of the same `n`
/// fragments, as a bound on one resolved, premultiplied linear channel
/// whose weighted mean colour is `mean` (accumulated colour over
/// accumulated weight) under revealage `reveal`.
///
/// RGBA16F rounds each blend to the nearest half float, a relative error
/// of at most u = 2^-11 of the running sum (the sums only grow: every term
/// is non-negative), and the first fragment's own rounding depends on
/// which fragment comes first: n order-dependent roundings, so each sum of
/// one order is within n·u of the exact one, and two orders within 2n·u of
/// each other; likewise the revealage product. The resolved channel
/// `mean · (1 − reveal)` then moves by at most
/// `mean · (1 − reveal) · 2·(2n·u) + mean · reveal · 2n·u`
/// `= 2n·u · mean · (2 − reveal)` (first order).
pub fn weighted_order_bound(n: u32, mean: f32, reveal: f32) -> f32 {
    let u = 2f32.powi(-11);
    2.0 * n as f32 * u * mean * (2.0 - reveal.clamp(0.0, 1.0))
}

/// [`weighted_order_bound`] as SDR channel codes after the sRGB transfer
/// at linear value `linear`: its slope there times the bound, rounded up
/// to whole codes (two values any closer can still round to neighbouring
/// codes).
pub fn weighted_order_codes(n: u32, mean: f32, reveal: f32, linear: f32) -> u32 {
    let x = linear.clamp(1e-6, 1.0);
    let slope = if x <= 0.0031308 {
        12.92
    } else {
        1.055 / 2.4 * x.powf(1.0 / 2.4 - 1.0)
    };
    (weighted_order_bound(n, mean, reveal) * slope * 255.0).ceil() as u32
}

#[cfg(test)]
mod tests {
    use super::supports_lists;

    #[test]
    fn supports_lists_checks_fragment_stage_storage_limit() {
        let flags = wgpu::DownlevelFlags::FRAGMENT_WRITABLE_STORAGE
            | wgpu::DownlevelFlags::INDEPENDENT_BLEND;
        let mut limits = wgpu::Limits {
            max_storage_buffers_per_shader_stage: 8,
            max_storage_buffers_in_fragment_stage: 4,
            ..wgpu::Limits::default()
        };
        assert!(
            !supports_lists(flags, &limits),
            "must reject when fragment stage allows fewer than 8 storage buffers"
        );
        limits.max_storage_buffers_in_fragment_stage = 8;
        assert!(supports_lists(flags, &limits));
        limits.max_inter_stage_shader_variables = 15;
        assert!(
            !supports_lists(flags, &limits),
            "must reject where an effect's list fragment cannot read its 16 inter-stage variables"
        );
    }
}
