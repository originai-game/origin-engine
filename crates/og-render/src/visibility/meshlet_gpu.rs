//! The meshlet path on the GPU (`meshlet.rs` states what it computes):
//! the camera pass's clustered batches, after GPU culling (`cull_gpu.rs`)
//! has culled and compacted their instances.
//!
//! Per frame: the batch table is written (each clustered batch's mesh, its
//! surviving instances' region and the word of GPU culling's draw arguments
//! that counts them, its first work item and workgroup), then one compute
//! pass (`meshlet_cull.wgsl`) runs a workgroup per instance a batch could
//! have kept: it picks the instance's level, tests the level's clusters
//! against the frustum, their normal cones and GPU culling's depth pyramid
//! (when that frame has one), and marks the visible cluster slots.
//! `compact` builds both work lists in row/instance/cluster order with a
//! blocked prefix scan. The prepass and the lit pass then draw each batch
//! once, 64 × 3 vertices per visible cluster, by vertex pulling
//! (`meshlet.wgsl`): no index or vertex buffer is bound.
//!
//! The clusters of every clustered mesh live in pools rebuilt when the set
//! of clustered meshes changes (models load rarely): the mesh table (each
//! mesh's sphere and levels), the clusters and their indices. Each mesh's
//! own f32 vertices are read where they are.
//!
//! The shadow passes (each cascade and local light face) are views of the
//! same dispatch: a row per batch and view, each view's planes in a table
//! (view 0 the camera's). A shadow view's clusters are tested against its
//! planes alone (no normal cone: a caster's back faces are what a front-
//! sided caster draws; no pyramid: it is the camera's), at the level the
//! camera picks, and drawn with the shadow module's pulling entry points
//! (`meshlet_shadow.wgsl`).
//!
//! What the path takes is [`RenderScene::meshlet_drawable`] plus what only
//! the renderer knows (a lightmapped or compact mesh stays on the regular
//! path), and only under GPU culling; the planar reflection, views and
//! probes draw the same instances' level 0 as before.

use crate::meshlet::{CLUSTER_TRIANGLES, MeshClusters};
use crate::{Batch, Faces, RenderScene, Side};
use glam::{Mat4, Vec3, Vec4};
use rustc_hash::FxHashMap;
use std::sync::Arc;

pub(crate) const MESHLET_WGSL: &str = wgsl!("meshlet.wgsl");
/// The meshlet cull's module.
pub(crate) fn cull_source() -> String {
    format!(
        "{}{}{}{}",
        wgsl!("meshlet_cull.wgsl"),
        wgsl!("cull_plane.wgsl"),
        wgsl!("cull_hiz.wgsl"),
        crate::lod::wgsl_source()
    )
}
pub(crate) const MESHLET_SHADOW_WGSL: &str = wgsl!("meshlet_shadow.wgsl");
pub(crate) const MESHLET_DEPTH_WGSL: &str = wgsl!("meshlet_depth.wgsl");
pub(crate) const MESHLET_RASTER_WGSL: &str = wgsl!("meshlet_raster.wgsl");
pub(crate) const MESHLET_INDEX_WGSL: &str = wgsl!("meshlet_index.wgsl");
pub(crate) const MESHLET_SWAY_WGSL: &str = wgsl!("meshlet_sway.wgsl");

/// The foliage's deformation every pull reads (the vegetation's
/// foliage_sway.wgsl, foliage_season.wgsl and foliage_canopy.wgsl, then meshlet_sway.wgsl).
fn sway_source() -> String {
    format!(
        "{}{}{}{MESHLET_SWAY_WGSL}",
        crate::foliage::WIND_WGSL,
        crate::foliage::WIND_LEAN_WGSL,
        crate::foliage::WGSL
    )
}

/// The visibility buffer's rasteriser and setup (after instance.wgsl).
pub(crate) fn raster_source() -> String {
    format!(
        "{}{}{}{MESHLET_RASTER_WGSL}",
        crate::LIBRARY_WGSL,
        crate::INSTANCE_WGSL,
        sway_source()
    )
}

/// The full WebGPU tier composes both paths with PCSS. Share the built-in
/// module so the browser sees one copy of the PBR fragment entry points.
/// Authored hooks still use the ordinary source without vertex pulling.
pub(crate) fn shares_pbr(info: &crate::RenderInfo) -> bool {
    cfg!(target_arch = "wasm32")
        && info.tier == crate::Tier::Full
        && info.caps.contains(crate::Caps::VERTEX_STORAGE)
}

/// Standard built-in PBR with additional vertex pulling and resolve entries.
pub(crate) fn lit_source(planar: bool) -> String {
    format!(
        "{}{}{MESHLET_WGSL}",
        crate::lit_source_with(&crate::hooks::default_hooks(), planar),
        sway_source()
    )
}

/// The early phase's depth module.
pub(crate) fn depth_source() -> String {
    format!(
        "{}{}{}{MESHLET_DEPTH_WGSL}",
        crate::LIBRARY_WGSL,
        crate::INSTANCE_WGSL,
        sway_source()
    )
}

/// The params buffer's second slot (the late phase's), a uniform offset.
const PARAMS_SLOT: u64 = 256;

/// The shadow casters' module: the standard shadow module (the built-in
/// hooks) and the pulling entry points.
pub(crate) fn shadow_source() -> String {
    format!(
        "{}{}{MESHLET_SHADOW_WGSL}",
        crate::shadow_source(&crate::hooks::default_hooks()),
        sway_source()
    )
}

/// Planes per view in the view table (`meshlet_cull.wgsl` `VIEW_PLANES`):
/// a cascade's frustum is its box and the camera slice it sweeps, at most
/// cull_gpu.rs's 12.
pub(crate) const VIEW_PLANES: usize = 12;
/// Rows per view in the view table: its planes, its eye and pixels per
/// unit, its projection (`meshlet_cull.wgsl` `VIEW_ROWS`).
const VIEW_ROWS: usize = VIEW_PLANES + 2;

/// The planes of a view the cull tests: its first [`VIEW_PLANES`].
fn tested(planes: &[Vec4]) -> &[Vec4] {
    &planes[..planes.len().min(VIEW_PLANES)]
}

/// vec4 rows per mesh in the mesh table: its sphere, its level count, one
/// per level, then the levels' errors (`meshlet_cull.wgsl` `MESH_ROWS`,
/// meshlet_compact.wgsl).
const MESH_ROWS: usize = 2 + MAX_LEVELS + MAX_LEVELS / 4;
const MAX_LEVELS: usize = 8;
/// vec4s per cluster in the cluster pool.
const CLUSTER_ROWS: usize = 3;
/// A batch's work items start at a multiple of this (8-byte items: a
/// 256-byte storage offset, the most any device asks).
const ITEM_ALIGN: u32 = 32;
const WORKGROUPS_PER_ROW: u32 = 65535;

/// `struct Params` in meshlet_cull.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    view_proj: [[f32; 4]; 4],
    lod: [f32; 4],
    sizes: [u32; 4],
    phase: [u32; 4],
    soft: [u32; 4],
    chunks: [u32; 4],
}

/// `struct RasterParams` in meshlet_raster.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct RasterParams {
    view_proj: [[f32; 4]; 4],
    size: [u32; 4],
    soft: [u32; 4],
    stylise: [f32; 4],
    /// This frame's wind and the last drawn frame's (`foliage::foliage_winds`).
    wind: [crate::foliage::FoliageWind; 2],
    /// The leaves' year (`foliage::LeafCalendar::gpu`).
    leaf_year: [[f32; 4]; 2],
}

/// `struct MeshletDraw` in meshlet_sway.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct DrawParams {
    flags: [u32; 4],
    wind: [crate::foliage::FoliageWind; 2],
    /// The leaves' year (`foliage::LeafCalendar::gpu`).
    leaf_year: [[f32; 4]; 2],
}

/// `struct BatchRow` in meshlet_cull.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct BatchRow {
    pub mesh_slot: u32,
    pub first_instance: u32,
    pub instances: u32,
    pub first_item: u32,
    pub first_workgroup: u32,
    pub flags: u32,
    /// Its view: 0 the camera, then the frame's shadow views.
    pub view: u32,
    /// The most clusters an instance of its mesh draws: the stride of its
    /// cluster slots (`meshlet_cull.wgsl` `vis`).
    pub most: u32,
}

/// One clustered batch of this frame in one view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MeshletDraw {
    /// Its index in the frame's batches.
    pub batch: u32,
    /// The view it is drawn in (0: the camera).
    pub view: u32,
    /// Whether that view is drawn lit (not a shadow pass).
    pub lit: bool,
    /// Its row in the batch table: its draw's offset in `draws`.
    pub row: u32,
    pub first_item: u32,
    /// Its small clusters go to the visibility buffer and are drawn by
    /// its resolve (the camera's row of an occluder batch).
    pub soft: bool,
}

/// [`BatchRow::flags`]: the normal cone may cull.
const FLAG_CONE: u32 = 1;
/// [`BatchRow::flags`]: its small clusters go to the visibility buffer
/// (the camera's row of an occluder batch, `meshlet_cull.wgsl`).
const FLAG_SOFT: u32 = 2;
/// [`BatchRow::flags`]: the side its material draws, from bit 2 (0 the
/// front, 1 the back, 2 both): the compute rasteriser's face culling.
const FLAG_SIDE_SHIFT: u32 = 2;
/// The most clusters one frame rasterises in compute; past them the
/// cull draws the rest by the hardware.
pub(crate) const SOFT_CAP: u32 = 1 << 16;

/// One mesh's rows in the mesh table.
type MeshRows = [[u32; 4]; MESH_ROWS];

/// The clusters `c` takes in the pool: a DAG's are followed by as many
/// again, what each is selected by.
pub(crate) fn pool_clusters(c: &MeshClusters) -> usize {
    c.clusters.len() * if c.dag { 2 } else { 1 }
}

/// The mesh table's rows and the cluster pool's for one mesh, its
/// clusters' first indices offset by `index_base`, its levels' first
/// clusters by `cluster_base`, its vertices at `vertex_base` of the vertex
/// pool; `None` past [`MAX_LEVELS`] levels.
///
/// A level's row is its first cluster, its count and its error; in a DAG
/// the least error of its clusters and the largest of their parents', so
/// an instance skips a level none of whose clusters it can draw. The second
/// row's w is then the radius, about the mesh's centre, that holds every
/// error sphere (0: a chain).
pub(crate) fn pool_rows(
    c: &MeshClusters,
    index_base: u32,
    cluster_base: u32,
    vertex_base: u32,
) -> Option<(MeshRows, Vec<[u32; 4]>)> {
    if c.levels.len() > MAX_LEVELS || c.clusters.is_empty() {
        return None;
    }
    let bits = |v: f32| v.to_bits();
    let first = &c.clusters[0];
    let mut mesh = [[0u32; 4]; MESH_ROWS];
    mesh[0] = [
        bits(first.error_center.x),
        bits(first.error_center.y),
        bits(first.error_center.z),
        bits(first.error_radius),
    ];
    let holds = c.clusters.iter().filter(|_| c.dag).fold(0.0f32, |r, cl| {
        r.max(first.error_center.distance(cl.error_center) + cl.error_radius)
            .max(first.error_center.distance(cl.parent_center) + cl.parent_radius)
    });
    // (Past the rounding of the distances compared with it.)
    mesh[1] = [c.levels.len() as u32, vertex_base, 0, bits(holds * 1.0001)];
    for (k, l) in c.levels.iter().enumerate() {
        let own = &c.clusters[l.clusters.start as usize..l.clusters.end as usize];
        let (least, most) = if c.dag {
            own.iter().fold((f32::MAX, 0.0f32), |(least, most), cl| {
                (least.min(cl.error), most.max(cl.parent_error))
            })
        } else {
            (l.error, 0.0)
        };
        mesh[2 + k] = [
            cluster_base + l.clusters.start,
            own.len() as u32,
            bits(least),
            bits(most),
        ];
        mesh[2 + MAX_LEVELS + k / 4][k % 4] = bits(l.error);
    }
    let mut rows = Vec::with_capacity(pool_clusters(c) * CLUSTER_ROWS);
    for (k, l) in c.levels.iter().enumerate() {
        for cl in &c.clusters[l.clusters.start as usize..l.clusters.end as usize] {
            rows.push([index_base + cl.first, cl.triangles, k as u32, 0]);
            rows.push([
                bits(cl.center.x),
                bits(cl.center.y),
                bits(cl.center.z),
                bits(cl.radius),
            ]);
            rows.push([
                bits(cl.cone_axis.x),
                bits(cl.cone_axis.y),
                bits(cl.cone_axis.z),
                bits(cl.cone_cutoff),
            ]);
        }
    }
    for cl in c.clusters.iter().filter(|_| c.dag) {
        let sphere = |c: Vec3, r: f32| [bits(c.x), bits(c.y), bits(c.z), bits(r)];
        rows.extend([
            sphere(cl.error_center, cl.error_radius),
            sphere(cl.parent_center, cl.parent_radius),
            [bits(cl.error), bits(cl.parent_error), cl.slot, 0],
        ]);
    }
    Some((mesh, rows))
}

/// One clustered mesh's ranges inside [`Pools`].
struct PoolEntry {
    clusters: Arc<MeshClusters>,
    foliage: Option<Arc<crate::meshlet::MeshFoliage>>,
    revision: u64,
    mesh_slot: u64,
    cluster_range: (u64, u64),
    index_range: (u64, u64),
    vertex_range: (u64, u64),
    foliage_range: Option<(u64, u64)>,
    vertex_bytes: u64,
    foliage_bounds: Option<crate::foliage::FoliageBounds>,
}

/// The clusters of every clustered mesh, on the GPU, backed by incremental
/// [`crate::gpu::ranges::GrowableSlab`]s.
struct Pools {
    entries: FxHashMap<usize, PoolEntry>,
    /// The clustered meshes the pools had no room for, by what each was: tried
    /// again only once a mesh comes, goes or changes.
    refused: FxHashMap<usize, (Arc<MeshClusters>, u64)>,
    /// Per mesh index: its slot in the mesh table, the most clusters an
    /// instance draws and the most chunks of 64 it has tested.
    slots: FxHashMap<usize, (u32, u32, u32)>,
    meshes: crate::gpu::ranges::GrowableSlab,
    clusters: crate::gpu::ranges::GrowableSlab,
    indices: crate::gpu::ranges::GrowableSlab,
    /// Every clustered mesh's f32 vertices and each foliage mesh's deformation
    /// region (allocated in 64-byte vertex slots so existing offsets never shift).
    vertices: crate::gpu::ranges::GrowableSlab,
    /// Each foliage mesh's slot and the bounds of its deformation, and the
    /// margin last written into its mesh row.
    foliage: Vec<(u32, crate::foliage::FoliageBounds, f32)>,
}

impl Pools {
    fn bytes(&self) -> u64 {
        self.meshes.bytes() + self.clusters.bytes() + self.indices.bytes() + self.vertices.bytes()
    }
}

/// Points the cluster rows of a foliage mesh (`rows`, [`pool_rows`]'s) at
/// its region of the vertex pool, `region` vec4s from the pool's start:
/// each cluster's first row's w is the region plus one (0: no foliage).
/// `rows` ends with the clusters (no DAG's selection).
/// The region is [`crate::meshlet::MeshFoliage::pool_rows`].
pub(crate) fn pool_foliage(rows: &mut [[u32; 4]], region: u32) {
    for r in rows.iter_mut().step_by(CLUSTER_ROWS) {
        r[3] = region + 1;
    }
}

pub(crate) mod compact;
mod vis;

mod draw;
mod encode;
mod pipelines;
mod plan;
mod reuse;
mod setup;

use draw::*;
pub(crate) use plan::*;

pub(crate) struct MeshletGpu {
    /// The visibility buffer: the camera's small clusters rasterised in
    /// compute and resolved per batch ([`vis`]).
    vis_buffer: vis::VisBuffer,
    /// Whether the effects are on of the batches whose small clusters go to
    /// the visibility buffer once it can resolve them.
    soft_awaited: Vec<(bool, crate::pipeline_features::Features)>,
    /// The wind field's lean the foliage sways by (`wind_field.rs`).
    wind_field: wgpu::TextureView,
    inst_layout: wgpu::BindGroupLayout,
    cluster_layout: wgpu::BindGroupLayout,
    /// `[cull_instances, finalize_chunks, cull_clusters]`, asked for when made (gpu/deferred.rs).
    cull: crate::deferred::Deferred<[wgpu::ComputePipeline; 3]>,
    compact: compact::Compact,
    reuse: reuse::Reuse,
    pub(crate) draw_layout: wgpu::BindGroupLayout,
    /// `(faces, effects, dissolve)`: opaque batches (`dissolve == false`) omit
    /// `DISCARD` and `alpha_to_coverage` to preserve hardware Early-Z / HSR.
    /// Compiled asynchronously via [`Variants`] / [`Deferred`].
    lit: FxHashMap<
        (Faces, bool, bool),
        crate::pipeline_features::Variants<crate::deferred::Deferred<wgpu::RenderPipeline>>,
    >,
    /// `(faces, dissolve)`: opaque prepass omits `DISCARD` for Early-Z.
    prepass: FxHashMap<(Faces, bool), crate::pipeline_features::RenderVariants>,
    /// The lit module ([`lit_source`]) and its planar slot.
    lit_module: Option<(bool, crate::deferred::Module)>,
    /// The shadow casters' pipelines by (side, the whole vertex for an
    /// alpha-tested or dissolving material), and their module.
    shadow: FxHashMap<(Faces, bool), crate::deferred::Deferred<wgpu::RenderPipeline>>,
    shadow_module: Option<crate::deferred::Module>,
    pools: Option<Pools>,
    params: wgpu::Buffer,
    views: wgpu::Buffer,
    /// Whether each of the camera's cluster slots was visible, two halves
    /// of `vis_half` words (last frame's and this frame's, swapped by
    /// `vis_parity`); `vis_clear`: clear both before the next use.
    vis: wgpu::Buffer,
    vis_half: u64,
    vis_parity: bool,
    vis_clear: bool,
    /// Per sorted slot, the level the camera drew it at last plus one (0:
    /// none), the LOD hysteresis' history (`meshlet_cull.wgsl`
    /// `drawn_levels`), for `levels_n` slots: cleared when that changes.
    levels: wgpu::Buffer,
    levels_n: u32,
    levels_serial: Option<u64>,
    depth_module: wgpu::ShaderModule,
    depth_pipeline_layout: wgpu::PipelineLayout,
    depth_group: wgpu::BindGroup,
    depth_pipelines: FxHashMap<(Faces, u32), crate::deferred::Deferred<wgpu::RenderPipeline>>,
    draw_params: wgpu::Buffer,
    batches: wgpu::Buffer,
    /// What `params`, `views`, `draw_params` and `batches` hold, written
    /// by changes only (the passes only read them): a frame whose camera
    /// and batches stand still sends none of them.
    held: HeldTables,
    items: wgpu::Buffer,
    draws: wgpu::Buffer,
    /// The cluster dispatch's arguments cannot alias its writable draw table.
    dispatch: wgpu::Buffer,
    /// Balanced 64-cluster work chunks emitted by `cull_instances` for `cull_clusters`.
    chunks: wgpu::Buffer,
    no_pyramid: wgpu::TextureView,
    /// Cached `[inst_group, cluster_group]` and the bound resources/sizes key.
    cull_groups: Option<CullGroupsCache>,
    /// Per mesh: its draw group and what it binds (the buffers, and the
    /// bytes of `items` its window binds, and where its vertices start).
    mesh_groups: FxHashMap<usize, (DrawBound, wgpu::BindGroup)>,
    /// The bytes of `items` a draw group binds from a batch's first work
    /// item (its dynamic offset): the frame's largest batch's items.
    window: u64,
    /// This frame's clustered batches (empty: the path is off this frame).
    pub(crate) frame: Vec<MeshletDraw>,
    max_binding: u64,
}

fn storage(
    binding: u32,
    read_only: bool,
    stages: wgpu::ShaderStages,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: stages,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

/// What a mesh's draw group binds: its buffers, the bytes of `items` its
/// window binds, and its vertex binding `(offset, size)`.
type DrawBound = (Vec<wgpu::Buffer>, (u64, u64, Option<u64>));
type CullGroupsCache = (
    Vec<wgpu::Buffer>,
    Option<wgpu::TextureView>,
    (u64, u64),
    [wgpu::BindGroup; 2],
);

fn uniform(binding: u32, stages: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: stages,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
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

fn storage_usage() -> wgpu::BufferUsages {
    wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST
}

/// Grows `buf` to hold `size` bytes; whether it was replaced.
/// What [`MeshletGpu`]'s tables hold as last written.
#[derive(Default)]
struct HeldTables {
    params: crate::upload::DirtyUpload,
    views: crate::upload::DirtyUpload,
    draw_params: crate::upload::DirtyUpload,
    batches: crate::upload::DirtyUpload,
}

fn grow(
    device: &wgpu::Device,
    buf: &mut wgpu::Buffer,
    label: &str,
    size: u64,
    usage: wgpu::BufferUsages,
) -> bool {
    if size <= buf.size() {
        return false;
    }
    *buf = buffer(device, label, size.next_power_of_two(), usage);
    true
}

impl MeshletGpu {
    /// Drops scene-owned cluster pools and cached bind groups on scene switch.
    pub fn reset_scene(&mut self) {
        self.pools = None;
        self.cull_groups = None;
        self.mesh_groups.clear();
        self.reuse.reset_scene();
    }

    /// After the submit of a frame it encoded.
    pub fn after_submit(&mut self) {
        self.reuse.after_submit();
    }

    /// Bytes of the lists and tables a frame's culling writes and draws from.
    pub fn list_bytes(&self) -> u64 {
        [
            &self.params,
            &self.views,
            &self.vis,
            &self.levels,
            &self.draw_params,
            &self.batches,
            &self.items,
            &self.draws,
            &self.dispatch,
            &self.chunks,
        ]
        .map(wgpu::Buffer::size)
        .iter()
        .sum::<u64>()
            + self.compact.bytes()
            + self.reuse.bytes()
            + self.vis_buffer.bytes()
    }

    /// Total GPU bytes held by the clustered meshlet pools.
    pub fn pool_bytes(&self) -> u64 {
        self.pools.as_ref().map_or(0, Pools::bytes)
    }
}
