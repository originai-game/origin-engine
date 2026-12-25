//! GPU-driven culling: the frustum and occlusion tests,
//! the compaction of the visible instances and the draws' instance counts
//! run in compute, and every mesh pass submits indexed indirect draws, on
//! every device with compute and indirect draws whatever the frame's size.
//! The CPU path ([`crate::Renderer::cull`]) is the GL tier's (no compute)
//! and takes frames this cannot (buffers over the device limits).
//!
//! The skinned instances and baked crowds are culled beside the instances
//! ([`SkinnedCull`]): each one's posed world box (its joints' bind boxes
//! moved by its pose, a crowd's clip's over every frame) stands as an
//! instance after the sorted ones, tested against every pass's planes and
//! the camera's pyramid, and its record is compacted into the pass's
//! region of [`GpuCulling::skinned`] for the skinned draws. Secondary views
//! are passes of their own (their planes and layers).
//!
//! Per frame: the sorted instances are uploaded once (region 0 of
//! `instances`); stage A tests them against every shadow face, the planar
//! reflection and, for last frame's visible occluders, the camera; the
//! occluders are drawn into a depth buffer of their own; a depth pyramid
//! (the farthest depth per texel, every level) is built from it; stage B
//! tests the camera pass's instances against the frustum and the pyramid.
//! The occluders are drawn at this frame's camera, so the pyramid holds
//! real depth: an instance whose box lies behind it everywhere would draw
//! no pixel, and the frontmost occluder at a pixel is never behind its own
//! depth, so occlusion never removes a visible pixel. Each pass's visible instances land, batch by
//! batch in sorted order, in its own region (a deterministic prefix sum,
//! not atomics, decides where).
//!
//! A frame with no batch that can occlude, or with no earlier frame's
//! camera visibility in `scan` (the first frame, or after the buffer
//! grew), has no occluders to draw: it skips the occluders' pass, their
//! depth, the pyramid and the camera pass's occlusion test, and culls
//! every pass against its planes in one compute pass.
//!
//! The counts the CPU path knows at once (culled, occluded, triangles,
//! shadow casters), and the triangles of the instances the occluders hid
//! (counted per instance, so the camera pass's drawn and hidden triangles
//! can be checked against the CPU path's in view), come back through a small readback ring, for the frames
//! after [`crate::Renderer::request_culling_counts`] only: a frame's
//! [`crate::FrameStats`] carries those of the newest frame that has
//! landed (`counts_lag` frames old), and [`crate::Renderer::finish_stats`]
//! waits for the frame's own natively (copying them late for the last
//! frame encoded).

use crate::{Batch, DEPTH_FORMAT, Faces, GpuMaterial, GpuMesh, INSTANCE_STRIDE};
use glam::{Mat4, Vec4};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

mod counts;
mod encode;
mod pyramid;
mod setup;

pub(crate) use pyramid::*;

/// A GPU cull's rows as a pass draws them (the crowd cull's, read by the
/// pass that draws the crowds' cards): one row per culled view, the row's
/// compacted records and each of its draws' indirect arguments.
pub(crate) trait CulledRows {
    /// Row `row`'s records, a vertex buffer's slice.
    fn row_records(&self, row: u32) -> wgpu::BufferSlice<'_>;
    /// The buffer and byte offset row `row`'s draw `draw` reads its
    /// indirect arguments from.
    fn draw_args(&self, row: u32, draw: u32) -> (&wgpu::Buffer, u64);
}

/// The four stages of a cull that keeps what it keeps in order (the
/// instances' and the crowds'): each item's visibility and count, the
/// blocks' sums into their prefix, each item's prefix
/// (`shaders/cull_compact.wgsl`), then the module's own scatter of what it
/// keeps to where the prefix says.
pub(crate) struct CullStages {
    visibility: wgpu::ComputePipeline,
    scan_blocks: wgpu::ComputePipeline,
    prefix: wgpu::ComputePipeline,
    scatter: wgpu::ComputePipeline,
}

impl CullStages {
    /// The stages of `module` (its `visibility`, `scan_blocks`, `prefix`
    /// and `scatter` entry points) over `layout`.
    pub(crate) fn new(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        module: &wgpu::ShaderModule,
    ) -> CullStages {
        let stage = |entry: &str| compute_stage(device, layout, module, entry);
        CullStages {
            visibility: stage("visibility"),
            scan_blocks: stage("scan_blocks"),
            prefix: stage("prefix"),
            scatter: stage("scatter"),
        }
    }

    /// Runs the stages over `rows` rows of `blocks` workgroups of items
    /// each, with the bind group already set.
    pub(crate) fn run(&self, pass: &mut wgpu::ComputePass<'_>, blocks: u32, rows: u32) {
        pass.set_pipeline(&self.visibility);
        pass.dispatch_workgroups(blocks, rows, 1);
        pass.set_pipeline(&self.scan_blocks);
        pass.dispatch_workgroups(1, rows, 1);
        pass.set_pipeline(&self.prefix);
        pass.dispatch_workgroups(blocks, rows, 1);
        pass.set_pipeline(&self.scatter);
        pass.dispatch_workgroups(blocks, rows, 1);
    }
}

/// One compute stage of a cull's module.
pub(crate) fn compute_stage(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    entry: &str,
) -> wgpu::ComputePipeline {
    crate::traffic::create_compute_pipeline(
        device,
        &wgpu::ComputePipelineDescriptor {
            label: Some(entry),
            layout: Some(layout),
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: crate::pipeline_cache::of(device).as_ref(),
        },
    )
}

const CULL_WGSL: &str = concat!(
    "//#if SUBGROUPS && WASM_TARGET\nenable subgroups;\n//#endif\n",
    wgsl!("instance.wgsl"),
    wgsl!("cull.wgsl"),
    "//#if SUBGROUPS\n//#include \"cull_scan_sg.wgsl\"\n//#else\n//#include \"cull_scan.wgsl\"\n//#endif\n",
    wgsl!("cull_compact.wgsl"),
    wgsl!("cull_plane.wgsl"),
    wgsl!("cull_box.wgsl"),
    wgsl!("cull_hiz.wgsl")
);
const CULL_SCAN_WGSL: &str = wgsl!("cull_scan.wgsl");
const CULL_SCAN_SG_WGSL: &str = wgsl!("cull_scan_sg.wgsl");
const HIZ_WGSL: &str = wgsl!("hiz.wgsl");
pub(crate) const DEPTH_WGSL: &str = concat!(wgsl!("instance.wgsl"), wgsl!("cull_depth.wgsl"));

/// True when the device supports `Tier::Full` subgroup ops and 256-lane compute workgroups.
pub(crate) fn supports_subgroup_256(device: &wgpu::Device) -> bool {
    let lim = device.limits();
    device.features().contains(wgpu::Features::SUBGROUP)
        && lim.max_compute_invocations_per_workgroup >= 256
        && lim.max_compute_workgroup_size_x >= 256
}

/// WebGPU browsers (wasm32) require `enable subgroups;`, whereas wgpu-core's
/// Naga frontend parses subgroup builtins directly and rejects the directive.
pub(crate) const SUBGROUP_HEADER: &str = if cfg!(target_arch = "wasm32") {
    "enable subgroups;\n"
} else {
    ""
};

/// Composes a `cull_scan`-based compute module (`cull.wgsl`, `crowd_cull.wgsl`,
/// `meshlet_compact.wgsl`) for Compat (WG=128 Blelloch) or `Tier::Full`
/// (`Caps::SUBGROUP`, WG=256) via `ShaderComposer`.
pub(crate) fn compose_scan_source(template: &str, subgroup: bool) -> String {
    use og_gpu::shader_composer::{ConstValue, ShaderComposeRequest, ShaderDefines, compose};
    let mut defines = ShaderDefines::NONE.with(ShaderDefines::SUBGROUPS, subgroup);
    if cfg!(target_arch = "wasm32") {
        defines |= ShaderDefines::WASM_TARGET;
    }
    let wg = if subgroup { 256 } else { 128 };
    compose(&ShaderComposeRequest {
        source: template,
        defines,
        consts: &[("WG", ConstValue::U32(wg))],
        includes: &[
            ("cull_scan.wgsl", CULL_SCAN_WGSL),
            ("cull_scan_sg.wgsl", CULL_SCAN_SG_WGSL),
        ],
        ..ShaderComposeRequest::new(template)
    })
    .expect("valid cull scan WGSL composition")
}

/// The instance cull shader, either Compat (WG=128 Blelloch) or `Tier::Full`
/// (`Caps::SUBGROUP`, WG=256).
pub(crate) fn cull_source(subgroup: bool) -> String {
    compose_scan_source(CULL_WGSL, subgroup)
}

/// Planes per pass (a cascade's box and the slice planes facing the light).
const MAX_PLANES: usize = 12;

/// The planes of a pass's volume the cull tests: its first [`MAX_PLANES`].
pub(crate) fn tested(planes: &[Vec4]) -> &[Vec4] {
    &planes[..planes.len().min(MAX_PLANES)]
}
/// Compat fallback workgroup size (`cull.wgsl` `WG`).
const WORKGROUP_COMPAT: u32 = 128;
/// `Tier::Full` subgroup workgroup size.
const WORKGROUP_SUBGROUP: u32 = 256;
const READBACKS: usize = 3;

const TRANSPARENT: u32 = 1;
const OCCLUDER: u32 = 2;
const OCCLUDABLE: u32 = 4;
const FOLIAGE: u32 = 8;
/// A skinned batch ([`SkinnedCull`]): its instances are boxes, its records
/// the skinned instances'.
const SKINNED: u32 = 16;
/// Left out of the shadow passes (a batch that casts no shadow).
const NO_CAST: u32 = 32;
// cull.wgsl's SKINNED_FLOATS: the floats of a skinned instance's record.
const _: () = assert!(crate::skin::SKINNED_INSTANCE_STRIDE == 28 * 4);

/// The skinned instances a frame culls beside its instances: each one's
/// posed world box (`skin::skinned_box`), tested as an instance whose
/// matrix takes the unit box to it, and its record, which each pass
/// compacts into its region of [`GpuCulling::skinned`] for the skinned
/// draws, batch by batch as the instances' (`skin.rs`).
pub(crate) struct SkinnedCull<'a> {
    /// The skinned batches, `first` and `count` over `records`.
    pub batches: &'a [Batch],
    pub records: &'a [crate::skin::SkinnedInstanceGpu],
    pub boxes: &'a [(glam::Vec3, glam::Vec3)],
}

impl SkinnedCull<'_> {
    /// The instances the batches cover (the records past them are the CPU
    /// lists' copies).
    pub fn len(&self) -> u32 {
        self.batches
            .iter()
            .map(|b| b.first + b.count)
            .max()
            .unwrap_or(0)
    }
}

/// The instance record whose matrix takes the unit box (centre 0, half
/// extent 1) to the box `lo..hi`: the culling's stand-in for a skinned
/// instance, so its frustum test is the box's and its occlusion test the
/// box's screen rectangle.
fn box_transform(lo: glam::Vec3, hi: glam::Vec3) -> crate::instances::GpuTransform {
    let (c, e) = ((lo + hi) * 0.5, (hi - lo).max(glam::Vec3::ZERO) * 0.5);
    crate::instances::gpu_transform(&(Mat4::from_translation(c) * Mat4::from_scale(e)))
}

/// What a pass draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PassKind {
    /// Every batch inside the planes (shadow cascades and light faces).
    Shadow,
    /// The opaque batches inside the planes (the planar reflection).
    Reflection,
    /// Last frame's visible occluders inside the camera's planes.
    Occluders,
    /// The opaque batches inside the camera's planes and not behind the
    /// occluders' depth.
    Main,
}

impl PassKind {
    fn code(self) -> u32 {
        match self {
            PassKind::Shadow => 0,
            PassKind::Reflection => 1,
            PassKind::Occluders => 2,
            PassKind::Main => 3,
        }
    }
}

pub(crate) struct CullPass {
    pub kind: PassKind,
    pub planes: Vec<Vec4>,
    /// The three.js layer mask it draws: a batch whose mask shares no bit
    /// with it draws nothing and counts as neither inside nor culled.
    pub layers: u32,
    /// The batches its draws are counted for in the frame's stats (a
    /// shadow layer drawn over its static shadow cache draws only some of
    /// what it culls: `shadow_cache.rs`); `None`: every batch.
    pub counted: Option<Vec<u32>>,
}

/// `struct PassGpu` in cull.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PassGpu {
    planes: [[f32; 4]; MAX_PLANES],
    info: [u32; 4],
}

/// `struct Params` in cull.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    counts: [u32; 4],
    sizes: [u32; 4],
    motion: [u32; 4],
    view_proj: [[f32; 4]; 4],
}

/// `struct BatchGpu` in cull.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct BatchGpu {
    first: u32,
    count: u32,
    index_count: u32,
    flags: u32,
    bounds: [f32; 4],
    extent: [f32; 3],
    /// The batch's three.js layer mask.
    layers: u32,
}

/// The GPU's counts for one frame (see the module docs). They are
/// counted after the frame's draws are encoded, so a frame's stats carry
/// an earlier frame's (`counts_lag`): with the instances moving between
/// frames, `culled` plus what was drawn need not add up to the frame's
/// instances.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct GpuCounts {
    pub frame: u64,
    /// Opaque instances outside the camera's planes.
    pub culled: u32,
    /// Opaque instances inside them that the occluders hid.
    pub occluded: u32,
    /// Triangles of the camera pass's instance draws.
    pub triangles: u64,
    /// Triangles of the instances counted in `occluded`, counted on their
    /// own (not as the difference of two other counts).
    pub occluded_triangles: u64,
    /// Instance draws across the shadow passes.
    pub shadow_casters: u32,
}

/// The words after the draws and counters that the crowd cull
/// (`crowd_cull.wgsl` `counts`) adds its own counts into: the members'
/// records outside the camera's planes, inside them but occluded, the
/// occluded ones' triangles, the camera's drawn triangles and the shadow
/// passes' records; then the camera's triangles the meshlet path drew
/// (`meshlet_cull.wgsl`, copied by `MeshletGpu::encode`). Zeroed by
/// [`GpuCulling::encode`]; a frame without crowds or meshlets leaves them so.
pub(crate) const CROWD_COUNT_WORDS: u64 = 8;

/// The word after the crowds' counts that holds the meshlet path's triangles.
const MESHLET_TRIANGLES: usize = 5;

/// What a readback's words mean.
#[derive(Clone)]
struct CountLayout {
    frame: u64,
    batches: u32,
    kinds: Vec<PassKind>,
    /// Per pass, the batches it counts ([`CullPass::counted`]).
    counted: Vec<Option<Vec<u32>>>,
    /// Triangles per instance, per batch.
    triangles: Vec<u64>,
    opaque: u32,
    /// The camera pass's words copied after the counts (`scan[0..seen)`,
    /// one per culled instance: the cull record's, `cull_record.rs`); 0
    /// in a publish build, which keeps no record.
    seen: u32,
}

impl CountLayout {
    /// The words of the draws buffer the counts are read from: per (pass,
    /// batch) a draw, per pass its inside count, per batch its hidden count,
    /// then the crowds' counts ([`CROWD_COUNT_WORDS`]).
    fn words(passes: usize, batches: u32) -> u64 {
        Self::crowd_word(passes, batches) + CROWD_COUNT_WORDS
    }

    /// The first of the crowds' count words.
    fn crowd_word(passes: usize, batches: u32) -> u64 {
        passes as u64 * (batches as u64 * 5 + 1) + batches as u64
    }

    /// The bytes a readback of this layout holds: the counts, then the
    /// camera pass's words.
    fn bytes(&self) -> u64 {
        (Self::words(self.kinds.len(), self.batches) + self.seen as u64) * 4
    }

    /// Copies the frame's counts (from `args`) and the camera pass's
    /// words (from `scan`) into `to`.
    fn copy(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        (args, scan): (&wgpu::Buffer, &wgpu::Buffer),
        to: &wgpu::Buffer,
    ) {
        let counts = Self::words(self.kinds.len(), self.batches) * 4;
        encoder.copy_buffer_to_buffer(args, 0, to, 0, counts);
        if self.seen > 0 {
            encoder.copy_buffer_to_buffer(scan, 0, to, counts, self.seen as u64 * 4);
        }
    }

    fn counts(&self, words: &[u32]) -> GpuCounts {
        let b = self.batches as usize;
        let p = self.kinds.len();
        let draws = |g: usize| (0..b).map(move |i| (i, words[(g * b + i) * 5 + 1]));
        let inside = |g: usize| words[p * b * 5 + g];
        let hidden = |i: usize| words[p * b * 5 + p + i];
        let mut c = GpuCounts {
            frame: self.frame,
            ..GpuCounts::default()
        };
        for (g, kind) in self.kinds.iter().enumerate() {
            match kind {
                PassKind::Shadow => {
                    c.shadow_casters += match &self.counted[g] {
                        Some(only) => only
                            .iter()
                            .map(|&i| words[(g * b + i as usize) * 5 + 1])
                            .sum(),
                        None => draws(g).map(|(_, n)| n).sum::<u32>(),
                    };
                }
                PassKind::Main => {
                    let drawn: u32 = draws(g).map(|(_, n)| n).sum();
                    c.triangles = draws(g).map(|(i, n)| self.triangles[i] * n as u64).sum();
                    c.culled = self.opaque.saturating_sub(inside(g));
                    c.occluded = inside(g).saturating_sub(drawn);
                    c.occluded_triangles =
                        (0..b).map(|i| self.triangles[i] * hidden(i) as u64).sum();
                }
                PassKind::Reflection | PassKind::Occluders => {}
            }
        }
        let crowd = &words[Self::crowd_word(p, self.batches) as usize..];
        c.culled += crowd[0];
        c.occluded += crowd[1];
        c.occluded_triangles += crowd[2] as u64;
        c.triangles += crowd[3] as u64 + crowd[MESHLET_TRIANGLES] as u64;
        c.shadow_casters += crowd[4];
        c
    }
}

struct Readback {
    buffer: wgpu::Buffer,
    /// Set by `map_async`'s callback: whether the mapping succeeded.
    mapped: Arc<Mutex<Option<bool>>>,
    /// The frame copied into it, until it is read.
    layout: Option<CountLayout>,
    /// Copied but not yet asked to map (that happens after the submit).
    unmapped: bool,
    /// The counts this frame's stats were given in its place.
    applied: GpuCounts,
}

/// Which SPD Hi-Z kernel a pass runs.
#[derive(Clone, Copy)]
enum HizKind {
    Base,
    Reduce,
    Tail,
}

/// One multi-level SPD Hi-Z dispatch (writes 1..=4 mip levels).
struct HizPass {
    kind: HizKind,
    group: wgpu::BindGroup,
    dispatch: (u32, u32),
}

/// The depth pyramid and the views and SPD groups that build it.
struct Pyramid {
    size: (u32, u32, u32),
    depth: wgpu::TextureView,
    full: wgpu::TextureView,
    levels: u32,
    passes: Vec<HizPass>,
}

/// What [`GpuCulling`]'s tables hold as last written (`view`, `params`,
/// `passes` and `batches`, which the cull only reads).
#[derive(Default)]
struct HeldTables {
    view: crate::upload::DirtyUpload,
    params: [crate::upload::DirtyUpload; 2],
    passes: crate::upload::DirtyUpload,
    batches: crate::upload::DirtyUpload,
}

/// Previous-frame static transforms supplied to [`GpuCulling::encode`].
pub(crate) enum Previous<'a> {
    /// No previous-transform compaction this frame (`motion[0]` bit 0 = 0).
    Absent,
    /// `GpuCulling::previous` region 0 already holds this frame's previous
    /// transforms bit-for-bit (`motion[0]` bit 0 = 1, skip CPU gather & upload).
    Same,
    /// Upload these transforms into region 0; `steady` is true when they match
    /// the current frame's transforms and sway so subsequent still frames can
    /// pass [`Previous::Same`].
    Data {
        transforms: &'a [crate::instances::GpuTransform],
        steady: bool,
    },
    /// Patch only the ascending `(slot, transform)` pairs into region 0 when
    /// its prefix is already known and unchanged outside `pairs`.
    Patch {
        pairs: &'a [(u32, crate::instances::GpuTransform)],
        steady: bool,
    },
}

pub(crate) struct GpuCulling {
    layout: wgpu::BindGroupLayout,
    /// Asked for when it is made; the frame culls on the CPU until they
    /// are ready (gpu/deferred.rs).
    stages: crate::deferred::Deferred<CullStages>,
    hiz_layout: wgpu::BindGroupLayout,
    hiz_pipelines: crate::deferred::Deferred<[wgpu::ComputePipeline; 3]>,
    hiz_counts: [wgpu::Buffer; 4],
    hiz_dummy: [wgpu::TextureView; 4],
    depth_module: wgpu::ShaderModule,
    depth_pipeline_layout: wgpu::PipelineLayout,
    depth_pipelines: HashMap<(Faces, bool, u32), crate::deferred::Deferred<wgpu::RenderPipeline>>,
    view: wgpu::Buffer,
    view_group: wgpu::BindGroup,
    params: [wgpu::Buffer; 2],
    /// Every pass's planes and kind (`PassGpu`), the stage of the other
    /// passes first and the camera's after: sized for the frame's passes,
    /// so a frame culls as many as it has (every cascade and shadowed
    /// light face) on any device.
    passes: wgpu::Buffer,
    pub instances: wgpu::Buffer,
    /// The skinned instances' records ([`SkinnedCull`]): region 0 the
    /// frame's, region g + 1 pass g's visible ones, each region as long as
    /// the skinned instances.
    pub skinned: wgpu::Buffer,
    /// The skinned instances this frame culls, and where their boxes start
    /// among the instances (after the sorted ones).
    pub skinned_n: u32,
    pub skinned_base: u32,
    /// What the static prefix of `instances` holds, written by changes only.
    upload: crate::upload::DirtyUpload,
    /// What region 0 of `skinned` holds, written by changes only.
    skinned_upload: crate::upload::DirtyUpload,
    /// The [`crate::instances::Sorted::content`] the static prefix of `instances` holds.
    uploaded_content: Option<u64>,
    /// Update serial of the static prefix currently resident in `instances`.
    uploaded_serial: Option<u64>,
    /// Reusable scratch buffer for skinned bounding-box transforms uploaded after static instances.
    skinned_boxes: Vec<crate::instances::GpuTransform>,
    /// Reusable scratch for coalescing sparse `Previous::Patch` slot runs.
    patch_scratch: Vec<crate::instances::GpuTransform>,
    /// Reusable scratch combining static and skinned batches when `ns > 0`.
    all_batches_scratch: Vec<Batch>,
    /// Cached static-prefix `BatchGpu` table keyed on
    /// `(scene_id, batches_rev, asset_rev, mesh_bounds_rev, static_batch_count)`.
    static_batches_key: Option<(u64, u64, u64, u64, usize)>,
    static_batch_table: Vec<BatchGpu>,
    batch_table_scratch: Vec<BatchGpu>,
    batches_uploaded_clean: bool,
    /// The previous transforms, laid out as `instances` (region 0 at the
    /// sorted slots, the camera pass's visible ones in its region): TAA's
    /// object motion for GPU-culled batches (the prepass and the meshlet
    /// path read them). A placeholder while no frame had object motion.
    pub previous: wgpu::Buffer,
    previous_upload: crate::upload::DirtyUpload,
    /// Set to `Some(content)` only after uploading `Previous::Data { steady: true }`,
    /// allowing subsequent still frames to pass `Previous::Same`.
    previous_matches_content: Option<u64>,
    /// What the tables hold, written by changes only: a frame whose
    /// camera and batches stand still sends none of them.
    held: HeldTables,
    /// Bytes of transforms the last `encode` wrote.
    pub uploaded: u64,
    batches: wgpu::Buffer,
    scan: wgpu::Buffer,
    pub args: wgpu::Buffer,
    /// Optional tail of `args`: (pass, batch) to instance-count word,
    /// then pooled indexed draws in submission order. Not read back.
    scene_args: Vec<u32>,
    /// Last `(args_words, scene_args)` uploaded into `args`.
    uploaded_scene_args: Option<(usize, Vec<u32>)>,
    groups: Option<[wgpu::BindGroup; 2]>,
    pyramid: Option<Pyramid>,
    /// Bound in the pyramid's place until a frame needs one.
    no_pyramid: wgpu::TextureView,
    /// Whether `scan` holds a frame's camera visibility (the occluders a
    /// frame may draw): false until a frame culled its camera pass, and
    /// again when the buffer is replaced.
    primed: bool,
    /// Whether the last `encode` built the pyramid (it had occluders).
    occlusion: bool,
    /// Whether the last `encode` left the pyramid to the meshlet path
    /// alone: nothing is drawn into the occluders' depth before it.
    clusters_occlude: bool,
    readbacks: Vec<Readback>,
    latest: Option<GpuCounts>,
    /// The newest frame's camera-pass words landed and not yet taken
    /// ([`Self::take_seen`]).
    seen: Option<(u64, Vec<u32>)>,
    /// The last encoded frame's layout and given counts (`finish` copies
    /// its counts late when it found no readback free).
    last: Option<(CountLayout, GpuCounts)>,
    /// Whether the last frame encoded asked for its counts
    /// ([`Self::copy_counts`] takes it).
    copy: bool,
    max_binding: u64,
    /// This frame's layout: instances, batches, passes.
    pub n: u32,
    pub b: u32,
    /// The first skinned batch in the batch table (after the instances').
    skinned_base_batch: u32,
    /// Each pass's tested planes and layers, as this frame's cull tests
    /// them ([`Self::may_keep`]).
    volumes: Vec<(Vec<Vec4>, u32)>,
    /// Each (pass, batch) draw's args in a buffer of its own, which draws
    /// read instead of `args` on WebKit (`indirect_own.rs`): the occluders'
    /// copied before their depth pass, the others the frame's draws ask
    /// for copied after the cull ([`Self::draw_copies`]); `None` elsewhere.
    per_draw: Option<crate::indirect_own::DrawnArgs>,
    /// Every pass's draw args copied in the cull's own command buffer,
    /// none noted (`encode`'s `eager_copies`: a frame whose passes are
    /// submitted one by one, `Renderer::set_gpu_serial`).
    eager_copies: bool,
    /// Compute workgroup width (`128` on Compat, `256` with `Caps::SUBGROUP`).
    workgroup: u32,
    /// When true (`INDIRECT_FIRST_INSTANCE` and no per-draw copy), static draws
    /// populate `first_instance = batch.first` so vertex buffer 1 binds once per
    /// pass and contiguous indirect runs coalesce into `multi_draw_indexed_indirect`.
    first_instance: bool,
}

fn storage(binding: u32, read_only: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn texture(
    binding: u32,
    sample_type: wgpu::TextureSampleType,
    multisampled: bool,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled,
        },
        count: None,
    }
}

fn buffer(
    device: &wgpu::Device,
    label: &str,
    size: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    crate::traffic::create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: Some(label),
            size: size.max(16),
            usage,
            mapped_at_creation: false,
        },
    )
}

/// `count` transforms from slot `first` of a buffer laid out as
/// [`GpuCulling::instances`].
fn sorted_range(buffer: &wgpu::Buffer, first: u32, count: u32) -> wgpu::BufferSlice<'_> {
    let start = first as u64 * INSTANCE_STRIDE;
    buffer.slice(start..start + count as u64 * INSTANCE_STRIDE)
}

impl GpuCulling {
    /// Clears per-scene retained upload keys when switching to a different `RenderScene`.
    pub(crate) fn reset_scene(&mut self) {
        self.uploaded_serial = None;
        self.uploaded_content = None;
        self.static_batches_key = None;
        self.batches_uploaded_clean = false;
        self.previous_matches_content = None;
    }

    /// Byte size required for `previous`: region 0 (static input transforms)
    /// plus region 1 (Main pass compacted static transforms), independent of
    /// total pass count and skinned instances.
    pub(crate) fn previous_bytes(base: usize) -> u64 {
        2 * base as u64 * INSTANCE_STRIDE
    }

    /// Whether `previous` region 0 is sized and known for sparse `Previous::Patch`.
    pub(crate) fn previous_patch_ready(&self, base: usize) -> bool {
        self.previous.size() >= Self::previous_bytes(base)
            && self
                .previous_upload
                .is_known(base * INSTANCE_STRIDE as usize)
    }

    /// Whether `previous` region 0 already holds the steady transforms for
    /// `content` and has capacity for `base` static instances without
    /// reallocating.
    pub(crate) fn previous_still_valid(&self, content: u64, base: usize) -> bool {
        self.previous_matches_content == Some(content)
            && Self::previous_bytes(base) <= self.previous.size()
    }

    /// Whether its pipelines are ready (asked for when not yet:
    /// gpu/deferred.rs).
    pub(crate) fn ready(&self) -> bool {
        self.stages.ready().is_some() & self.hiz_pipelines.ready().is_some()
    }

    /// Whether `n` instances and `skinned` skinned ones in `passes` passes
    /// (the most the frame can have) fit the device's storage binding
    /// limit.
    pub fn fits(&self, n: u32, skinned: u32, passes: usize) -> bool {
        let all = n as u64 + skinned as u64;
        all <= u32::MAX as u64
            && (passes as u64 + 1) * all * INSTANCE_STRIDE <= self.max_binding
            && (passes as u64 + 1) * skinned as u64 * crate::skin::SKINNED_INSTANCE_STRIDE
                <= self.max_binding
            && self.scan_words(all as u32, passes) * 4 <= self.max_binding
    }

    /// Whether `batches` batches' draws in `passes` passes (the most the
    /// frame can have) and their table fit the device's storage binding
    /// limit: the draws' args and counts ([`CountLayout::words`]).
    pub fn draws_fit(&self, batches: u32, passes: usize) -> bool {
        CountLayout::words(passes, batches) * 4 <= self.max_binding
            && batches as u64 * std::mem::size_of::<BatchGpu>() as u64 <= self.max_binding
    }

    /// Where pass `g`'s records of the skinned batch starting at `first`
    /// (over [`SkinnedCull::records`]) begin in [`Self::skinned`].
    pub fn skinned_region(&self, g: u32, first: u32) -> u32 {
        (g + 1) * self.skinned_n + first
    }

    fn scan_words(&self, n: u32, passes: usize) -> u64 {
        let blocks = n.div_ceil(self.workgroup) as u64;
        n as u64 + passes as u64 * (n as u64 + 1) + passes as u64 * blocks
    }

    /// The byte offset of pass `g`'s draw of batch `b` in `args`.
    pub fn draw_offset(&self, g: u32, b: u32) -> u64 {
        (g as u64 * self.b as u64 + b as u64) * 20
    }

    /// True when static indirect draws carry `first_instance = batch.first`.
    pub fn uses_first_instance(&self) -> bool {
        self.first_instance
    }

    pub fn scene_offset(&self, g: u32, batch: u32) -> Option<u64> {
        if self.scene_args.is_empty() {
            return None;
        }
        let word = self.scene_args[(g * self.b + batch) as usize];
        (word != 0).then(|| u64::from(word - 1) * 4)
    }

    /// The sorted instances as uploaded, uncut: `count` from `first`.
    pub fn sorted_instances_range(&self, first: u32, count: u32) -> wgpu::BufferSlice<'_> {
        sorted_range(&self.instances, first, count)
    }

    /// Their previous transforms, as [`Self::sorted_instances_range`].
    pub fn sorted_previous_range(&self, first: u32, count: u32) -> wgpu::BufferSlice<'_> {
        sorted_range(&self.previous, first, count)
    }

    /// Pass `g`'s compacted static instances slice (`(g + 1) * n .. (g + 2) * n`).
    pub fn pass_instances_slice(&self, g: u32) -> wgpu::BufferSlice<'_> {
        let base = ((g as u64 + 1) * self.n as u64 * INSTANCE_STRIDE).min(self.instances.size());
        let end = ((g as u64 + 2) * self.n as u64 * INSTANCE_STRIDE).min(self.instances.size());
        self.instances.slice(base..end)
    }

    /// Pass `g`'s compacted previous transforms slice (`Main` pass `g == 0`,
    /// static region 1: `base .. 2 * base`).
    pub fn pass_previous_slice(&self, g: u32) -> wgpu::BufferSlice<'_> {
        debug_assert_eq!(g, 0, "only PassKind::Main (g == 0) compacts previous");
        let sz = self.previous.size();
        let base = (self.skinned_base as u64 * INSTANCE_STRIDE).min(sz);
        let end = (2 * self.skinned_base as u64 * INSTANCE_STRIDE).min(sz);
        self.previous.slice(base..end)
    }

    /// Sub-range of `Main` pass `g == 0`'s compacted previous transforms for
    /// one static batch (`base + batch_first .. base + batch_first + count`).
    pub fn pass_previous_range(
        &self,
        g: u32,
        batch_first: u32,
        count: u32,
    ) -> wgpu::BufferSlice<'_> {
        debug_assert_eq!(g, 0, "only PassKind::Main (g == 0) compacts previous");
        let sz = self.previous.size();
        let start = ((self.skinned_base as u64 + batch_first as u64) * INSTANCE_STRIDE).min(sz);
        let end = (start + count as u64 * INSTANCE_STRIDE).min(sz);
        self.previous.slice(start..end)
    }

    /// The buffer and byte offset pass `g`'s draw of batch `b` reads its
    /// indirect args from: `args` at [`Self::draw_offset`], or the draw's
    /// own copy ([`Self::per_draw`], noted for [`Self::draw_copies`]).
    pub fn draw_args(&self, g: u32, b: u32) -> (&wgpu::Buffer, u64) {
        let slot = (g * self.b + b) as usize;
        match &self.per_draw {
            Some(own) if self.eager_copies => (own.copied(slot), 0),
            Some(own) => (own.drawn(slot), 0),
            None => (&self.args, self.draw_offset(g, b)),
        }
    }

    /// Whether pass `g` may keep one of `batch`'s instances: the batch is
    /// on one of its layers and reaches its planes ([`Batch::reaches`]).
    /// False where its draw there would draw nothing.
    pub fn may_keep(&self, g: u32, batch: &Batch) -> bool {
        self.volumes
            .get(g as usize)
            .is_none_or(|(planes, layers)| batch.layers & layers != 0 && batch.reaches(planes))
    }

    /// [`Self::draw_args`] of pass `g`'s draw of skinned batch `k`.
    pub fn skinned_draw_args(&self, g: u32, k: u32) -> (&wgpu::Buffer, u64) {
        self.draw_args(g, self.skinned_base_batch + k)
    }

    /// The copies of the draw args the frame's draws read
    /// ([`Self::per_draw`]), to submit after the cull's commands and
    /// before the draws'; `None` without per-draw args or such draws.
    pub fn draw_copies(&self, device: &wgpu::Device) -> Option<wgpu::CommandBuffer> {
        self.per_draw.as_ref()?.copies(device, &self.args)
    }

    /// Where pass `g`'s instances of the batch starting at `first` begin.
    pub fn region(&self, g: u32, first: u32) -> u32 {
        (g + 1) * self.n + first
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previous_buffer_sizing_depends_only_on_static_base() {
        assert_eq!(GpuCulling::previous_bytes(0), 0);
        assert_eq!(GpuCulling::previous_bytes(1024), 2 * 1024 * INSTANCE_STRIDE);
        assert_eq!(
            GpuCulling::previous_bytes(100_000),
            2 * 100_000 * INSTANCE_STRIDE
        );
    }
}
