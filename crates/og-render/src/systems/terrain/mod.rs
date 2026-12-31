//! Terrain (phase 2): a height field over a rectangle, drawn as a geometry
//! clipmap around the camera (`shaders/terrain.wgsl`), shaded with up to
//! sixteen layered materials (`shaders/terrain_lit.wgsl`), casting and
//! receiving the directional light's cascaded shadows, under the fog.
//!
//! [`TerrainData`] is the geometry (heights, an optional control map),
//! added once with [`crate::RenderScene::add_terrain`] and replaced with
//! [`crate::RenderScene::set_terrain`] (a runtime edit); a [`Terrain`] in
//! [`crate::RenderScene::terrains`] draws it this frame at an origin with
//! its layers.
//!
//! **The clipmap.** Level `l` is a grid of `ring` × `ring` quads of
//! `spacing · 2^l` metres centred on the camera, its centre snapped to
//! twice its spacing so its vertices never move in the world; every level
//! but the finest leaves out the quads the finer level covers. The levels
//! stop when the next one's hole would cover the whole terrain or lie past
//! the camera's far plane. Near its outer edge a level's odd vertices
//! slide onto the coarser grid (CDLOD's morph), so at the edge both levels
//! have the same vertices with the same heights: no cracks, no T-junctions,
//! and no pop when a level re-centres. Positions are computed in whole grid
//! units, so the shared vertices are bit-identical. Heights are sampled
//! bilinearly from an f32 storage buffer in the vertex shader; the normal
//! map (built from the heights on the GPU, mipmapped) and the control map
//! are filtered per pixel.
//!
//! **Layers.** Up to sixteen, each with its own albedo and normal map
//! (past four, the control map has a page of four channels per four
//! layers, the pages layers of the control array after their tile's
//! slot: no binding of their own). Each layer's weight is the control
//! map's channel (1 without a map, or past its pages) times its slope rule (degrees from flat) times its altitude rule
//! (metres above the origin), each a band with soft edges; with
//! `height_blend` > 0 the albedo's alpha (the layer's height map) sharpens
//! the transitions. Each pixel blends its four strongest layers (all of
//! them with four or fewer). Weights are normalised; where every weight
//! is 0 the first layer shows. A layer is sampled over world xz every `tile` metres,
//! triplanar, or by the two projections facing the surface (biplanar,
//! from above alone on gentle ground: a steep face does not streak), with an optional
//! normal map; `anti_tiling` hex-tiles each projection (Mikkelsen 2022,
//! the lattice placed in f64 from the world's zero so it does not move
//! with the render origin), `macro_tint` drifts its brightness and leans
//! patches towards its `macro_color`, `macro_relief` lays a
//! distance-adaptive relief over slopes (gullies and spurs whose octaves
//! come in as they span a few pixels), and `height_contrast` narrows its
//! height-blend window. A layer without maps takes a procedural grain.
//! The prepass reads only the layers' weights and heights for its
//! roughness, never their normal maps.
//!
//! **Far albedo.** Each resident tile's slot has a baked albedo and
//! roughness of its layers blended at its samples, every mip baked over
//! its own footprint (`renderer/far.rs`, `terrain_far_bake.wgsl`), made
//! when the tile arrives or the layers change. Where a pixel spans a
//! texel of the finest resident tile or more, the lit pass and the
//! prepass read it once instead of the layers (`terrain_far.wgsl`). A toon
//! style reads it at any distance on all but cliffs, a dab of paint at a time
//! (`terrain_lit.wgsl` `toon_dab`), and stands no stone up.
//! `RenderQuality::terrain` decides the hex-tiling, the macro relief's
//! octaves, the detail normals and a stamp's sky reads.
//!
//! **Holes.** [`TerrainData::holes`] cuts cells out (a cave mouth, a
//! pit): every tile carries its hole mask, a byte per cell at its samples
//! on its level ([`TerrainTile::holes`], `HoleCounts::tile_mask`: a
//! coarser cell a hole where most of its field cells are). Depth writers
//! discard fragments over holes of the finest resident tile, including
//! in shadows. The lit pass reusing prepass depth tests for equality.
//! No binding: the mask
//! rides in its slot's rows of the height buffer the passes already read,
//! three cells a word (`pack_hole_words`). Physics removes the same cells
//! from the height field (og-physics `HeightfieldDesc`), the field's mask
//! assembled from the tiles' (og-bundle `CookedTerrain::field`).
//!
//! **Layer maps.** The renderer packs a terrain's layer textures into two
//! texture arrays of its own, the albedos and the normal maps, one slice a
//! texture at one size, mipmapped (`renderer/pack.rs`), packed again only
//! when a layer's texture changes: the shaders read two sampled textures
//! whatever the layer count, each layer's slices in its uniform.

pub(crate) mod fx;
pub(crate) mod marks;
mod renderer;
pub(crate) use renderer::*;

mod passes;
mod rock_detail;
pub(crate) mod seam;
mod shading;
use passes::*;
pub(crate) use shading::*;

use crate::deferred::{AsModule, Deferred};
use crate::pipeline_features::{Features, Variants};
use crate::scene::TextureHandle;
use crate::terrain_tiles::{
    MAX_TERRAIN_PYRAMID, MAX_TERRAIN_TILES, TerrainLayout, TerrainTile, TerrainView,
    terrain_tiles_wanted,
};
use glam::{Mat4, Vec2, Vec3};

use crate::ground::*;
use std::sync::Arc;

/// A mesh drawn as part of a terrain this frame (a terrain stamp: a
/// cliff, an arch, an overhang): shaded with the terrain's layers in world
/// space, its own normals choosing them by their slope rules (rock on its
/// faces, the ground's layers on its top), and within `blend` metres above
/// the ground under it blended towards the ground's normal and look, so it
/// meets the terrain without a seam (the runtime-virtual-texture technique
/// without the texture: the terrain's material function is called
/// directly, `terrain_stamp.wgsl` `fs_stamp`). Drawn in every pass the
/// terrain is (the frame, the prepass, the shadows, reflections, probes
/// and views), with the terrain's visibility.
#[derive(Clone, Debug, PartialEq)]
pub struct TerrainStampDraw {
    /// Its terrain: an index into [`crate::RenderScene::terrains`].
    pub terrain: usize,
    pub mesh: crate::scene::MeshHandle,
    /// The mesh's model to world.
    pub transform: Mat4,
    /// Metres above the ground over which it takes the ground's look (0: none).
    pub blend: f32,
    /// The terrain layer its faces are drawn with past the blend (a cliff's
    /// rock), or none: the layers' own rules decide there.
    pub layer: Option<u32>,
    pub strata: Strata,
    /// How far (m) from the line it blends with the objects it meets that
    /// join ([`crate::InstanceFx::join`]), 0.32 at most (0: not at all).
    pub join: f32,
    /// What weather has done to it, or none: its vertices' colours are then
    /// how wet, stained, bleached and overgrown they are, 0 to 1.
    pub aged: Option<StampAged>,
    pub cast_shadows: bool,
}

/// How the colour of a stamp's own layer goes by the beds of its rock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Strata {
    /// It does not.
    None,
    /// In level bands so many metres high that wave and vary in tone.
    Bands(f32),
    /// Its vertices carry what multiplies it, in their tangents' xyz.
    Tinted,
    /// It has no rock: it is the hill's own surface, all of it drawn as the
    /// ground is, with what grows there.
    Ground,
}

/// How a stamp's weathering looks: what the rock's colour is multiplied by
/// where each change is complete.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StampAged {
    pub fade: [f32; 3],
    pub stain: [f32; 3],
    pub moss: [f32; 3],
    /// How wide its patches are (m), above 0, and how far it goes by them, 0
    /// to 1.
    pub patch: f32,
    pub patchiness: f32,
}

/// `TerrainLayerGpu` in terrain.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct LayerGpu {
    color: [f32; 4],
    mapping: [f32; 4],
    slope: [f32; 4],
    altitude: [f32; 4],
    /// xyz: the layer's uv at the scene's origin, whole repeats dropped
    /// (`origin.rs`): the layers' patterns stay put when it moves; w its
    /// displacement in world metres.
    offset: [f32; 4],
    /// Anti-tiling, height contrast, cover, macro tint.
    look: [f32; 4],
    /// The hex-tiling lattice at the scene's origin per plane ([`hex_lattice`]).
    hex: [[f32; 4]; 3],
    hex_base: [[i32; 4]; 2],
    /// xyz: the detail read's uv at the scene's origin, whole repeats
    /// dropped; w: its strength (0: not read).
    detail: [f32; 4],
    /// rgb: the colour the macro tint's patches lean towards, w: the macro
    /// relief.
    macro_color: [f32; 4],
    /// How many times finer than the layer's repeat the detail read is, the
    /// cell variation, the metres from one bed to the next and whether its
    /// texture lies one way.
    shape: [f32; 4],
    /// Its [`crate::PressedLook`], then its image's width over its height.
    pressed: [f32; 4],
}

/// `TerrainUniform` in terrain.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct TerrainGpu {
    /// The terrain's space to the world.
    model: [[f32; 4]; 4],
    /// Normals from the terrain's space to the world (the inverse transpose
    /// of `model`'s upper 3×3, as three padded columns).
    normal: [[f32; 4]; 3],
    origin: [f32; 4],
    extent: [f32; 4],
    params: [f32; 4],
    tiles: [f32; 4],
    /// x: the displacement's reach (the terrain's horizontal metres, 0:
    /// none), y: world metres per unit of the terrain's y, z: the
    /// terrain's y in its horizontal metres, w: lying snow's lift (world
    /// metres, [`snow_lift`]).
    displace: [f32; 4],
    view_proj: [[f32; 4]; 4],
    prev_view_proj: [[f32; 4]; 4],
    pyramid: [[f32; 4]; MAX_TERRAIN_PYRAMID as usize],
    layers: [LayerGpu; MAX_TERRAIN_LAYERS],
    /// `RenderQuality::terrain` ([`crate::TerrainQuality::uniform`]).
    quality: [f32; 4],
    /// The far albedo's read (terrain_far.wgsl): x the layers' mean macro
    /// relief, y world metres per unit of the terrain's x and z.
    far: [f32; 2],
    expose_soil: f32,
    /// How damp its open, level ground is, 0 to 1.
    damp: f32,
    /// x: the standing water's level in the layers' relief ([`flood`]).
    water: [f32; 4],
    /// Its halo after the tiles' slots: its first word, its samples and
    /// the control channels its cells hold (`cover_ground.wgsl`); and the
    /// first word of what is laid over it (0: nothing is).
    ring: [u32; 4],
    /// [`crate::TrackLook`], and whether it has tracks (terrain_tracks.wgsl).
    track: [f32; 4],
    track_edge: [f32; 4],
}

/// `TerrainLevel` in terrain.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct LevelGpu {
    center: [f32; 4],
    grid: [f32; 4],
    camera: [f32; 4],
    /// xy: the coarser level's centre (grid units), z: this level's first
    /// corner in the corner cache, w: the coarser level's.
    corners: [f32; 4],
}

const LEVEL_STRIDE: u64 = 256;

/// One clipmap level to draw: its uniform slot, its bounds and its
/// blocks' index ranges with their bounds (culled per pass: a block out
/// of the pass's view is not drawn; neighbours in view draw as one range).
#[derive(Clone, Debug)]
pub(crate) struct LevelDraw {
    pub offset: u32,
    pub center: Vec3,
    pub radius: f32,
    /// Each block's index range and its world box (min, max): those without
    /// a mark in their ground (`marks.rs`), and those with one.
    pub blocks: [Vec<(std::ops::Range<u32>, Vec3, Vec3)>; 2],
    /// What it draws of its skirt ([`RingRanges::skirt_of`]), with any of
    /// its blocks.
    pub skirt: Vec<std::ops::Range<u32>>,
}

/// The index ranges of `blocks` whose boxes `visible` admits, neighbours
/// in the buffer merged into one range.
pub(crate) fn visible_ranges(
    blocks: &[(std::ops::Range<u32>, Vec3, Vec3)],
    visible: impl Fn(Vec3, Vec3) -> bool,
) -> Vec<std::ops::Range<u32>> {
    let mut out: Vec<std::ops::Range<u32>> = Vec::new();
    for (r, lo, hi) in blocks {
        if r.is_empty() || !visible(*lo, *hi) {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.end == r.start => last.end = r.end,
            _ => out.push(r.clone()),
        }
    }
    out
}

/// One terrain ready to draw in this frame's passes.
pub(crate) struct TerrainDraw {
    pub group: wgpu::BindGroup,
    /// Its corner cache (`terrain_vertex.wgsl`), read by every pass that
    /// draws its levels (group 2), and written by [`encode_corners`].
    pub corners: wgpu::BindGroup,
    pub corners_write: wgpu::BindGroup,
    /// Corners per level: (ring + 1)².
    pub corner_count: u32,
    /// Per-level dirty bitmask (bit `k` set when level `k` needs `write_corners`).
    pub corners_dirty_mask: u32,
    /// Whether this terrain has cut holes (selects hole-free early-Z vs cut pipelines).
    pub has_holes: bool,
    /// Whether this terrain shares the prepass depth attachment (MRT + 1x).
    pub shares_prepass_depth: bool,
    /// The features its lit passes draw with this frame (pipeline_features.rs).
    /// Its blocks without a mark, and those with one.
    pub features: [Features; 2],
    pub levels: Vec<LevelDraw>,
    pub cast_shadows: bool,
    /// What its shadow is drawn from, by part (each level, each stamp that
    /// casts): (a hash of the terrain's content and the part's layout, its
    /// world sphere). A part whose hash changed reaches the static shadow
    /// cache's layers as a moved caster (`shadow_cache.rs`).
    pub shadow_parts: Vec<crate::shadow_cache::Part>,
    /// Its content's hash: heights, edits, streamed pages, layers, snow,
    /// flood and transform.
    pub content: u64,
    /// The same but its streamed pages: the surface it shows, at whatever
    /// level of detail.
    pub surface: u64,
    /// Its transform mirrors it: it draws with the pipelines that take
    /// clockwise as the front ([`TerrainPasses::lit`]).
    pub mirrored: bool,
    /// Its index in [`crate::RenderScene::terrains`].
    pub terrain: usize,
    /// The slots of its far albedo baked this frame ([`encode_corners`]).
    pub far_bake: Option<FarBake>,
    /// Its stamps this frame and their group (the stamp uniforms).
    pub stamps: Vec<StampDraw>,
    pub stamp_group: Option<wgpu::BindGroup>,
}

/// One terrain stamp to draw: its uniform slot, its mesh and its bounds.
#[derive(Clone, Debug)]
pub(crate) struct StampDraw {
    pub offset: u32,
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub count: u32,
    pub center: Vec3,
    pub radius: f32,
    pub cast_shadows: bool,
    /// Its own transform mirrors its mesh ([`TerrainDraw::mirrored`]).
    pub mirrored: bool,
    /// It has weathered ([`TerrainStampDraw::aged`]).
    pub aged: bool,
}

/// `TerrainStampUniform` in terrain.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct StampGpu {
    model: [[f32; 4]; 4],
    normal: [[f32; 4]; 3],
    to_terrain: [[f32; 4]; 4],
    params: [f32; 4],
    join: [f32; 4],
    aged: [[f32; 4]; 3],
}

impl StampGpu {
    /// `stamp` on a terrain placed by `terrain`.
    pub(crate) fn new(s: &TerrainStampDraw, terrain: Mat4) -> StampGpu {
        let n3 = glam::Mat3::from_mat4(s.transform).inverse().transpose();
        StampGpu {
            model: s.transform.to_cols_array_2d(),
            normal: [
                n3.x_axis.extend(0.0).to_array(),
                n3.y_axis.extend(0.0).to_array(),
                n3.z_axis.extend(0.0).to_array(),
            ],
            to_terrain: terrain.inverse().to_cols_array_2d(),
            params: [
                s.blend.max(0.0),
                terrain.y_axis.truncate().length(),
                match s.strata {
                    Strata::Ground => -1.0,
                    _ => s.layer.map_or(0.0, |l| l as f32 + 1.0),
                },
                match s.strata {
                    Strata::None | Strata::Ground => 0.0,
                    Strata::Bands(metres) => metres.max(0.0),
                    Strata::Tinted => -1.0,
                },
            ],
            join: [s.join.max(0.0), 0.0, 0.0, 0.0],
            aged: s.aged.map_or([[0.0; 4]; 3], |a| {
                let with = |[r, g, b]: [f32; 3], w| [r, g, b, w];
                [
                    with(a.fade, a.patch.max(1e-3)),
                    with(a.stain, a.patchiness),
                    with(a.moss, 0.0),
                ]
            }),
        }
    }
}

/// The stride of the stamps' uniform slots.
pub(crate) const STAMP_STRIDE: u64 = 256;

/// Seconds of tick time a streamed tile takes to fade in over its parent:
/// twelve ticks at 60 Hz, whatever the display's rate.
const FADE_SECONDS: f32 = 0.2;
/// The most ticks one frame steps the fades by; after a longer gap (ticks
/// stepped without frames, a capture-only run) every resident tile is in.
const FADE_CATCH_UP: u64 = 64;

/// [`TerrainRenderer::save`]: each resident tile's fade (data index, tile,
/// fade, the tile data's identity) and the tick the fades last stepped at.
#[derive(Clone, Default)]
pub(crate) struct TerrainSave {
    fades: Vec<(usize, u32, f32, usize)>,
    tick: Option<u64>,
}

/// One resident tile: its index and data, and how far it has faded in.
struct SlotTile {
    tile: u32,
    data: Arc<TerrainTile>,
    fade: f32,
}

/// One terrain data's GPU state: the tile arrays (one layer per slot), the
/// tile table, and what each slot holds.
struct GpuData {
    revision: u64,
    layout: TerrainLayout,
    capacity: u32,
    /// Bumped whenever the arrays are made again (bind groups name it).
    generation: u64,
    heights: wgpu::Buffer,
    normals: wgpu::Texture,
    normals_view: wgpu::TextureView,
    control: Option<(wgpu::Texture, wgpu::TextureView)>,
    table: wgpu::Buffer,
    table_cpu: Vec<f32>,
    table_rev: u64,
    last_settled: Option<bool>,
    slots: Vec<Option<SlotTile>>,
    by_tile: std::collections::HashMap<u32, usize>,
    /// What is laid over its field, after its halo's words.
    laid: Option<Arc<LaidGround>>,
    /// Its halo's words after the slots are its data's.
    ring_current: bool,
    range: (f32, f32),
    streamed: bool,
    /// Drawn in an earlier frame: tiles arriving now fade in.
    drawn: bool,
}

/// A corner cache's format as a texture.
const CORNERS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Uint;
/// What the terrain's compute pass writes as storage textures where the
/// vertex stage reads no storage: the corner cache and the far albedo.
pub(crate) const WRITTEN_FORMATS: [wgpu::TextureFormat; 2] = [CORNERS_FORMAT, FAR_FORMAT];

/// Backing store for a terrain's corner cache: a data texture on Compat or a
/// linear storage buffer on Tier::Full (`Caps::VERTEX_STORAGE`).
enum CornersBacking {
    Texture(crate::gpu::data_texture::DataTexture),
    Buffer {
        #[allow(dead_code)]
        buffer: wgpu::Buffer,
        cap: u32,
    },
}

impl CornersBacking {
    fn capacity(&self) -> u32 {
        match self {
            CornersBacking::Texture(t) => t.texels,
            CornersBacking::Buffer { cap, .. } => *cap,
        }
    }
}

struct Slot {
    uniform: wgpu::Buffer,
    levels: wgpu::Buffer,
    /// The bind group and what it was made from: (data index, data
    /// generation, the layers' textures).
    group: Option<(GroupKey, wgpu::BindGroup)>,
    /// Its layers' maps packed into the arrays the group binds.
    maps: Option<LayerMaps>,
    /// Its corner cache (data texture or linear storage buffer) and its
    /// groups to read and write it (made again, larger, when outgrown).
    corners: Option<(CornersBacking, wgpu::BindGroup, wgpu::BindGroup)>,
    /// Shared content fingerprint `(content, corner_count, needed)` for `corners`.
    corners_content: Option<(u64, u32, u32)>,
    /// Per-level fingerprints of the last inputs written into `corners`.
    corner_level_keys: [Option<u64>; MAX_TERRAIN_LEVELS],
    /// Hash of the last `TerrainGpu` uploaded to `uniform`.
    uniform_hash: Option<u64>,
    /// Hash of the last level table uploaded to `levels`.
    levels_hash: Option<u64>,
    /// Its far albedo over its data's slots.
    far: Option<FarAlbedo>,
}

type GroupKey = (usize, u64, MapsKey);

/// Draws [`Terrain`]s: the pipelines, each data's tiles, a uniform and
/// level buffer per drawn terrain, kept across frames.
pub(crate) struct TerrainRenderer {
    layout: wgpu::BindGroupLayout,
    /// Bakes the drawn terrains' far albedo (`renderer/far.rs`).
    far: FarBaker,
    passes: TerrainPasses,
    /// Discarded prepass colours for cameras needing only terrain depth.
    depth_targets: std::cell::RefCell<Option<[wgpu::TextureView; 4]>>,
    /// Draw every resident streamed tile faded in, without stepping the
    /// fades (a capture, `Renderer::render_capture`: tiles arrive by wall
    /// time, so a capture draws them settled).
    pub settled: bool,
    /// The features the frame's terrain pipelines draw with (the
    /// renderer's `frame_features`: every one in a capture).
    pub features: crate::pipeline_features::Features,
    /// The lit features the renderer is made without (pipeline_features.rs):
    /// without the weather on surfaces, lying snow lifts no ground.
    off: crate::pipeline_features::Features,
    /// Packs the terrains' layer maps into their arrays.
    packer: LayerPacker,
    vertex_storage: bool,
    layer_sampler: wgpu::Sampler,
    map_sampler: wgpu::Sampler,
    /// The grain of the layers without maps near the eye (`rock_detail.rs`).
    rock_detail: wgpu::TextureView,
    /// A white array for terrains without a control map.
    white_array: wgpu::TextureView,
    /// One index buffer holding every ring size drawn so far
    /// ([`ring_indices`], one after another), and each one's ranges in it.
    indices: Option<(wgpu::Buffer, Vec<(u32, RingRanges)>)>,
    scene: u64,
    datas: Vec<Option<GpuData>>,
    /// Reusable scratch buffer for rebuilding `GpuData::table_cpu`.
    table_scratch: Vec<f32>,
    /// Reusable scratch buffer for packing `LevelGpu` tables.
    level_scratch: Vec<u8>,
    /// Reusable scratch buffer and last hash for `stamp_slots` upload dedup.
    stamp_scratch: Vec<u8>,
    stamp_hash: Option<(usize, u64)>,
    /// The tick the streamed tiles' fades last stepped at.
    fade_tick: Option<u64>,
    /// The fades a restore brought back, for tiles uploaded at the next sync.
    restored: Option<TerrainSave>,
    slots: Vec<Slot>,
    /// What [`TerrainRenderer::prepare`] last planned is not encoded yet:
    /// the slots' keys name corners and far albedo nothing wrote.
    unwritten: bool,
    generations: u64,
    max_layers: u32,
    /// Tiles uploaded in the last prepare and resident after it.
    pub uploads: u32,
    pub resident: u32,
    /// The corner cache's group layouts: read by the levels' passes, written
    /// by its writer.
    corners_layout: wgpu::BindGroupLayout,
    corners_write_layout: wgpu::BindGroupLayout,
    /// The stamps' group layout (one uniform slot, dynamic offset), their
    /// uniform slots and group, and their meshes uploaded (by mesh index:
    /// the scene, the mesh's revision, its vertices and indices).
    stamp_layout: wgpu::BindGroupLayout,
    stamp_slots: Option<(u64, wgpu::Buffer, wgpu::BindGroup)>,
    stamp_meshes: std::collections::HashMap<usize, StampMesh>,
    /// The objects' seams with the ground (`seam.rs`), and whether this
    /// frame's scene has any.
    seam: seam::SeamGround,
    pub seams: bool,
    /// What has been pressed into the ground (`marks.rs`).
    pub marks: marks::MarksBuffer,
}

/// A stamp's mesh on the GPU.
struct StampMesh {
    scene: u64,
    revision: u64,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    bounds: (Vec3, Vec3),
}

pub(crate) const NORMALS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;

/// The tile table's size: one f32 per tile, four to a vector.
const TABLE_BYTES: u64 = MAX_TERRAIN_TILES as u64 * 4;

/// What [`TerrainRenderer::new`] builds its pipelines from.
pub(crate) struct TerrainPipelines<'a> {
    pub frame_layout: &'a wgpu::BindGroupLayout,
    pub shadow_layout: &'a wgpu::BindGroupLayout,
    /// The effect group's ([`fx::TerrainFx`]).
    pub fx_layout: &'a wgpu::BindGroupLayout,
    /// The lit features the renderer is made without (pipeline_features.rs):
    /// out of the lit source.
    pub off: crate::pipeline_features::Features,
    pub samples: u32,
    pub mrt: bool,
    /// Use a linear storage buffer for `terrain_corners` (`Caps::VERTEX_STORAGE`).
    pub vertex_storage: bool,
    /// Enable `Tier::Full` PCSS blocker-search shadows (`ShaderDefines::SHADOW_PCSS`).
    pub pcss: bool,
}

/// The lit, prepass and shadow pipelines of the terrain group layout and
/// the same three for the terrain's stamps ([`TerrainStampDraw`]), which
/// draw a mesh with the terrain's group and their own (group 2).
pub(crate) struct TerrainPasses {
    pub mrt: bool,
    /// The lit and prepass pipelines for the frame's features
    /// (pipeline_features.rs), indexed `[holes][mirrored]`: `[0]` is hole-free
    /// (no `discard`, depth-only shadow, early-Z intact) and `[1]` is hole-cut
    /// (compiled lazily only when a terrain has holes).
    pub lit: [[Variants<crate::deferred::Sampled<wgpu::RenderPipeline>>; 2]; 2],
    pub prepass: [[Variants<Deferred<wgpu::RenderPipeline>>; 2]; 2],
    pub shadow: [Deferred<wgpu::RenderPipeline>; 2],
    /// The stamps', indexed `[aged][mirrored]`.
    pub stamp_lit: [[Variants<crate::deferred::Sampled<wgpu::RenderPipeline>>; 2]; 2],
    pub stamp_prepass: [[Variants<Deferred<wgpu::RenderPipeline>>; 2]; 2],
    pub stamp_shadow: Deferred<wgpu::RenderPipeline>,
    /// The band where objects meet the ground (`seam.rs`).
    pub seam: Variants<crate::deferred::Sampled<wgpu::RenderPipeline>>,
    /// The corner cache's writer (`terrain_corners.wgsl`).
    pub corners: Deferred<wgpu::ComputePipeline>,
}

/// Which pass [`draw_levels`] draws: each terrain sets its own pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TerrainPass {
    Lit,
    Prepass,
    Shadow,
}

/// The pipeline layouts and modules [`terrain_passes`] builds from.
pub(crate) struct TerrainPassLayouts<'a> {
    pub frame: &'a wgpu::BindGroupLayout,
    pub shadow: &'a wgpu::BindGroupLayout,
    pub terrain: &'a wgpu::BindGroupLayout,
    pub stamp: &'a wgpu::BindGroupLayout,
    pub seam: &'a wgpu::BindGroupLayout,
    pub fx: &'a wgpu::BindGroupLayout,
    /// The corner cache read (the levels' passes) and written.
    pub corners: &'a wgpu::BindGroupLayout,
    pub corners_write: &'a wgpu::BindGroupLayout,
}

/// The system's modules for [`crate::shader_sources`]: a label and its WGSL.
pub(crate) fn shader_sources(add: &mut dyn FnMut(&str, String)) {
    add("terrain", crate::terrain::terrain_lit_source(false));
    add("terrain aged", crate::terrain::terrain_aged_source(false));
    add(
        "terrain shadow",
        crate::terrain::terrain_shadow_source(false),
    );
    add(
        "terrain corners",
        crate::terrain::terrain_corners_source(false),
    );
    add(
        "terrain far bake",
        crate::terrain::terrain_far_bake_source(),
    );
}

/// Terrain modules compiled only when [`crate::Caps::VERTEX_STORAGE`] is present.
pub(crate) fn vertex_storage_shader_sources(out: &mut Vec<crate::ShaderSource>) {
    let caps = crate::Caps::VERTEX_STORAGE;
    let lit = crate::terrain::terrain_lit_source(true);
    let corners = crate::terrain::terrain_corners_source(true);
    out.push(crate::ShaderSource::with_caps(
        "terrain (vertex storage)",
        lit,
        caps,
    ));
    out.push(crate::ShaderSource::with_caps(
        "terrain aged (vertex storage)",
        crate::terrain::terrain_aged_source(true),
        caps,
    ));
    out.push(crate::ShaderSource::with_caps(
        "terrain shadow (vertex storage)",
        crate::terrain::terrain_shadow_source(true),
        caps,
    ));
    out.push(crate::ShaderSource::with_caps(
        "terrain corners (vertex storage)",
        corners,
        caps,
    ));
    out.push(crate::ShaderSource::with_caps(
        "seam tiles",
        crate::terrain::seam_tiles_source(),
        caps,
    ));
}
