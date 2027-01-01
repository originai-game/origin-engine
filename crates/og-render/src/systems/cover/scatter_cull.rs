//! Scatter culling on the GPU (G4, `shaders/scatter_cull.wgsl`): before the
//! main camera's prepass and lit pass, each chunk of copies the CPU kept
//! (its bounds in the view) is culled copy by copy: past the distance,
//! outside the view, behind the frame's depth pyramid (`cull_gpu.rs`, the
//! Hi-Z its occluders and the meshlets' first phase drew; none without
//! one) or thinned by the scatter's density map. The survivors are
//! compacted in the chunk's order into the frame's copy list, and the
//! chunk's draws become indirect, so the prepass and the lit pass draw the
//! same copies.
//!
//! A scatter whose mesh has levels of detail or an impostor lists its
//! copies by what they draw: a region of the list per level, chosen by the
//! copy's distance against the level's error (the vegetation budget's
//! `lod_pixels`), then one
//! for the copies that draw as the card, so a far copy costs no pass its
//! mesh's vertices. Such a scatter also lists a second set, culled by the
//! distance and the density map alone, for shadows and planar reflections
//! (coarser, [`OFF_CAMERA_COARSER`]). A due cube shares a separate list
//! across its six faces at their own projection scale.
//! Sun cascades select foliage levels and whole-tree cards by their own
//! world texel size. Local lights still draw the original second set.
//!
//! The chunks' copies live in the pool's pages ([`ChunkPool`]), a slot a
//! chunk, so the frame's chunks are culled in a dispatch per page of the
//! pool (and of the list, and per density map), a workgroup per chunk:
//! a dispatch per chunk ran one after another (Metal's compute encoder
//! orders them), each one workgroup on one core. Nothing is read
//! back: the counts live on the GPU (van Muijden, *GPU-Based Procedural
//! Placement in Horizon Zero Dawn*, GDC 2017: placement on the GPU by the
//! cover kernel (`cover/place.rs`, whose chunks carry their count after
//! their copies), an instance set's chunks from the CPU, culling on the
//! GPU with Hi-Z).

use glam::{Mat4, Vec3, Vec4};
use std::collections::{HashMap, HashSet};

/// Copies a chunk holds at most (cover/place.rs `CHUNK_CELLS` squared):
/// one workgroup's eight per lane (scatter_cull.wgsl and cover_place.wgsl).
pub(crate) const MAX_CHUNK_COPIES: u32 = 1024;
/// Words per set in the draws buffer: an indexed draw a level, a plain one
/// (the card), a pad.
const SET_WORDS: u64 = (SCATTER_LEVELS as u64 + 1) * 5;
/// Two general sets, then the sun's compacted mesh sets (scatter_cull.wgsl).
const DRAW_WORDS: u64 = (2 + crate::frame::CASCADES as u64) * SET_WORDS;
/// The levels of detail a scatter draws at most: the mesh and four coarser
/// (`scatter_cull.wgsl` CULL_LEVELS: with the card six bits a set, and the
/// sets off the camera five to a word).
pub const SCATTER_LEVELS: usize = 5;
/// The draws of a set with buffers of their own (WebKit).
const OWN_DRAWS: usize = SCATTER_LEVELS + 1;
/// A mesh's coarser levels, finest first: each one's mesh and its error in
/// the mesh's units.
pub type ScatterLevels = [Option<(crate::MeshHandle, f32)>; SCATTER_LEVELS - 1];
/// How far past a level's switch its finer level still draws, as a share
/// of the switch's distance, the two crossfaded by the dither
/// (`scatter_cull.wgsl` CULL_LOD_FADE, `scatter_common.wgsl` scatter_cut)
/// so a copy changes level without popping; the card's crossfade is the
/// last tenth before its distance.
pub const LOD_FADE: f32 = 0.15;
/// A receding mesh can hold its crossfade this much farther than an
/// approaching card. The CPU reserves both envelopes (`cull_near`).
const CARD_HOLD: f32 = 0.15;
/// How much coarser than the main camera's a level's error may be in the
/// passes off it (shadow maps, probe faces, reflections), whose texels are
/// coarser than the frame's pixels.
pub const OFF_CAMERA_COARSER: f32 = 4.0;
/// Bytes a copy takes (instances.rs `GpuTransform`).
pub(crate) const COPY_BYTES: u64 = std::mem::size_of::<crate::instances::GpuTransform>() as u64;
/// A chunk's row in the items (`CullRow` in the shader): a dispatch's
/// first row is bound at its offset, which storage aligns to 256.
const ITEM_SLOT: u64 = 256;
/// A chunk's slot in the pool: a placed chunk's copies, count and draws
/// (`cover_place::CHUNK_BYTES`), at an offset storage may bind.
pub(crate) const SLOT_BYTES: u64 = crate::cover_place::CHUNK_BYTES.next_multiple_of(256);
/// The slots of the pool's first page; each next page has twice as many,
/// up to what one storage binding may be.
const FIRST_PAGE_SLOTS: u64 = 16;

/// A chunk's place in the pool ([`ChunkPool`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Slot {
    pub page: u32,
    pub index: u32,
    first: u16,
    class: u8,
}

impl Slot {
    /// Its first byte in its page.
    pub fn offset(&self) -> u64 {
        u64::from(self.index) * SLOT_BYTES + u64::from(self.first) * COPY_BYTES
    }
}

/// The pages the chunks' copies live in, a slot each, so the cull reads a
/// page's chunks through one binding: each page is a buffer the chunks are
/// placed into (vertex, storage, indirect) and its group as the cull reads
/// it, with its free slots (the lowest taken first).
pub(crate) struct ChunkPool {
    pages: Vec<(wgpu::Buffer, wgpu::BindGroup, Vec<u32>)>,
    // CPU instance sets need no placement tail. Split a slot into equal
    // power-of-two runs; reserve class zero for unsplit slots.
    runs: [Vec<Slot>; MAX_CHUNK_COPIES.ilog2() as usize + 1],
}

impl ChunkPool {
    /// A page's slots: twice the last's, within one storage binding.
    fn page_slots(page: usize, limits: &wgpu::Limits) -> u64 {
        let most = (page_copies(limits) * COPY_BYTES / SLOT_BYTES).max(1);
        (FIRST_PAGE_SLOTS << page.min(32)).min(most)
    }
}

/// A capacity for `need`: an eighth more, so a list that grows by a few
/// copies a frame is not made again each frame, and growth stays
/// geometric. The next power of two left up to half a list unused (First
/// Light: 128 MB of lists made at boot).
fn headroom(need: u64) -> u64 {
    need + need.div_ceil(8)
}

/// The most copies one page of the list holds on a device: what one
/// storage binding and one buffer may be, whichever is less. A frame's
/// chunks fill pages in order, none split across two, so a scatter of any
/// size culls within the device's limits.
fn page_copies(limits: &wgpu::Limits) -> u64 {
    limits
        .max_storage_buffer_binding_size
        .min(limits.max_buffer_size)
        / COPY_BYTES
}

/// Each chunk's page and its first place there, its `spans` filling pages
/// of `limit` places in order (a chunk that would cross a page's end
/// starts the next), and each page's places used.
fn paginate(spans: impl Iterator<Item = u64>, limit: u64) -> (Vec<(u32, u32)>, Vec<u64>) {
    let mut used = vec![0u64];
    let at = spans
        .map(|span| {
            debug_assert!(
                span <= limit,
                "a chunk's {span} places past a page's {limit}"
            );
            if used.last().is_some_and(|&u| u > 0 && u + span > limit) {
                used.push(0);
            }
            let page = used.len() - 1;
            let first = used[page];
            used[page] += span;
            (page as u32, first as u32)
        })
        .collect();
    (at, used)
}

pub(crate) fn source() -> String {
    [
        crate::LIBRARY_WGSL,
        crate::wind::WIND_COMMON_WGSL,
        crate::wind::WIND_LEAN_WGSL,
        crate::trample::READ_WGSL,
        wgsl!("foliage_sway.wgsl"),
        wgsl!("scatter_root.wgsl"),
        wgsl!("scatter_cull.wgsl"),
        wgsl!("cull_plane.wgsl"),
        wgsl!("cull_hiz.wgsl"),
        wgsl!("scatter_behind.wgsl"),
    ]
    .concat()
}

/// `CullView` in scatter_cull.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ViewGpu {
    view_proj: [[f32; 4]; 4],
    planes: [[f32; 4]; 6],
    camera: [f32; 4],
    sizes: [u32; 4],
    lod: [f32; 4],
    wind: [crate::foliage::FoliageWind; 2],
    trample: [f32; 4],
    shadow_error: [f32; crate::frame::CASCADES],
    cascades: [[[f32; 4]; 12]; crate::frame::CASCADES],
    across: [f32; crate::frame::CASCADES],
    receivers: [f32; crate::frame::CASCADES],
}

/// `CullItem` in scatter_cull.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct ItemGpu {
    to_terrain: [[f32; 4]; 4],
    item: [u32; 4],
    index_count: u32,
    placed: u32,
    extent: [f32; 2],
    shape: [f32; 4],
    counts: [u32; SCATTER_LEVELS - 1],
    errors: [f32; SCATTER_LEVELS - 1],
    bins: [u32; 4],
    source: [u32; 4],
    offset: [f32; 4],
    root: [f32; 4],
    sphere: [f32; 4],
    rest: [[f32; 4]; 2],
}

const _: () = assert!(std::mem::size_of::<ItemGpu>() as u64 == ITEM_SLOT);

/// One chunk to cull this frame, as the scatter renderer plans it.
#[derive(Clone, Copy)]
pub(crate) struct CullItem {
    /// Eye, relative focal length and (when drawing just one) cube face.
    pub probe: Option<(Vec4, Option<usize>)>,
    pub bounds: Vec4,
    /// Its scatter's id ([`crate::ScatterDraw::id`]), which its counts are
    /// added to ([`ScatterCounts`]), and whether its copies are counted
    /// there: a copy's first part's are, its further parts add their
    /// triangles alone.
    pub id: u64,
    pub first_part: bool,
    /// Placement and cell shared by all parts of a tree.
    pub cell: (usize, (u32, u32)),
    /// Where its copies are in the pool.
    pub slot: Slot,
    /// The terrain's space from the frame's, and its size there.
    pub to_terrain: Mat4,
    pub root_motion: Option<[f32; 4]>,
    /// Where its copies, placed about the terrain, stand in the frame.
    pub offset: glam::Vec3,
    pub extent: glam::Vec2,
    /// Its copies, the mesh's index count and radius about its origin,
    /// how far a copy moves at most and the scatter's distance (m).
    pub copies: u32,
    /// Placed on the GPU (`cover/place.rs`): before its count lands,
    /// `copies` is the slot capacity and the shader reads the count.
    pub placed: bool,
    pub index_count: u32,
    pub radius: f32,
    pub sphere: [f32; 4],
    pub rest: [[f32; 4]; 2],
    pub moves: f32,
    pub distance: f32,
    /// Fade start, top, sway and trample recovery, as drawn.
    pub root: [f32; 4],
    pub density_map: Option<crate::TextureHandle>,
    /// The mesh's coarser levels, in order: each one's index count and
    /// its error in metres at a copy's scale of 1.
    pub levels: [Option<(u32, f32)>; SCATTER_LEVELS - 1],
    /// The distance past which a unit-scale copy draws as the card (0: never), and
    /// whether this chunk draws that card (a model's first part does).
    pub card_from: f32,
    pub card: bool,
    /// Whether it lists the second set, for the passes off the camera.
    pub off_camera: bool,
    pub cascades: u32,
    /// Whether its shadow is drawn anew each frame (`ScatterBatch::still_shadow`
    /// is false): the cascades then list only what may shade something in view.
    pub redrawn: bool,
    /// The nearest and the farthest one of its copies stands from the
    /// camera along x and z (m), and the least and the greatest scale of
    /// one: the levels it has places for ([`CullItem::band`]).
    pub reach: (f32, f32),
    /// The same of those in the camera's view, where each was asked; the
    /// camera's set has no place for a level none of them draws.
    pub seen: Option<(f32, f32)>,
    pub scale: (f32, f32),
}

/// The regions a chunk lists in one set: the mesh's levels from `first`
/// (`count` of them; 0: none of its copies draws its mesh), then the
/// card's when it has one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Band {
    pub first: u32,
    pub count: u32,
    pub card: bool,
}

impl Band {
    fn regions(&self, stride: u32) -> u32 {
        self.count * stride + u32::from(self.card)
    }
    /// Its levels as `CullItem.bins` holds them.
    fn bits(&self) -> u32 {
        self.first | (self.count << 4)
    }
}

impl CullItem {
    fn places(&self) -> u32 {
        self.copies.min(MAX_CHUNK_COPIES)
    }
    fn levels(&self) -> u32 {
        1 + self.levels.iter().flatten().count() as u32
    }
    fn sets(&self) -> u32 {
        1 + u32::from(self.off_camera)
    }
    /// The regions a set whose levels switch at `lod` metres per metre of
    /// error has places for: the levels a copy between its nearest and
    /// its farthest may draw (the shader holds a copy to them), a card
    /// when one may stand in its crossfade or past it.
    fn band(&self, lod: f32, reach: (f32, f32)) -> Band {
        let (near, far) = if let Some((probe, _)) = self.probe {
            let depth = (self.bounds.truncate() - probe.truncate())
                .abs()
                .max_element();
            ((depth - self.bounds.w).max(0.0), depth + self.bounds.w)
        } else {
            (reach.0.max(0.0), reach.1.min(self.distance))
        };
        if near > far {
            return Band::default();
        }
        // The smallest copy starts the card band; the largest ends the mesh band.
        let (small, large) = self.scale;
        let card = self.card && self.card_from > 0.0 && far > 0.9 * self.card_from * small;
        let mesh_end = self.card_from * large * (1.0 + CARD_HOLD);
        if mesh_end > 0.0 && near >= mesh_end {
            return Band {
                card,
                ..Band::default()
            };
        }
        let level = |d: f32, scale: f32| {
            let coarser = self.levels.iter().map_while(|l| *l);
            coarser
                .enumerate()
                .filter(|(_, (_, error))| d > error * scale * lod)
                .map(|(l, _)| l as u32 + 1)
                .last()
                .unwrap_or(0)
        };
        // A copy past a switch draws its finer level too through the
        // crossfade (LOD_FADE).
        let first = level(near / (1.0 + LOD_FADE), large);
        let mesh_far = if mesh_end > 0.0 {
            far.min(mesh_end)
        } else {
            far
        };
        let last = level(mesh_far, small).max(first);
        Band {
            first,
            count: last - first + 1,
            card,
        }
    }
    /// Its two sets' regions; the second's are empty when it lists none.
    fn bands(&self, lod: [f32; 2]) -> [Band; 2] {
        if let Some((probe, _)) = self.probe {
            return [self.band(lod[0] * probe.w, self.reach), Band::default()];
        }
        let camera = self.band(lod[0], self.seen.unwrap_or(self.reach));
        match self.off_camera {
            true => [camera, self.band(lod[1], self.reach)],
            false => [camera, Band::default()],
        }
    }
}

/// Which of a culled chunk's sets a pass draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CullSet {
    /// The main camera's: what its view and the depth pyramid keep.
    Camera,
    /// The passes off the camera: every copy the scatter draws.
    OffCamera,
    Cascade(u32),
}

impl CullSet {
    fn index(self) -> u32 {
        match self {
            Self::Camera => 0,
            Self::OffCamera => 1,
            Self::Cascade(i) => 2 + i,
        }
    }
}

/// Where a culled chunk draws from: its first place in the list, and how
/// its regions are laid out from there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Culled {
    pub item: u32,
    camera_items: u32,
    /// The page of the list it is in ([`ScatterCull::list`]) and its first
    /// place there.
    pub page: u32,
    pub first: u32,
    /// The places each region holds.
    places: u32,
    /// Mesh stride in GpuTransforms; cards always take one.
    stride: u32,
    /// Each set's regions (the second's empty when it lists none).
    bands: [Band; 2],
    shadow: Band,
    shadow_slots: u32,
    sets: u32,
    cascades: u32,
}

// The readback prefix is level-major so adjacent chunks share one indirect
// call. Probe-only chunks follow it, each with a private set of arguments.
fn draw_word(item: u32, camera_items: u32, set: u32, level: u32) -> u64 {
    let word = u64::from(set) * SET_WORDS + u64::from(level) * 5;
    if item < camera_items {
        word * u64::from(camera_items) + u64::from(item) * 5
    } else {
        u64::from(item) * DRAW_WORDS + word
    }
}

impl Culled {
    /// Whether it lists `set` (the camera's always).
    pub fn has(&self, set: CullSet) -> bool {
        set.index() < self.sets + self.cascades
    }
    fn band(&self, set: CullSet) -> Band {
        match set {
            CullSet::Cascade(_) => self.shadow,
            _ => self.bands[set.index() as usize],
        }
    }
    /// Whether `set` has a region for the mesh's `level`, and one for the
    /// card: a draw of any other would draw nothing.
    pub fn lists_level(&self, set: CullSet, level: u32) -> bool {
        let b = self.band(set);
        level >= b.first && level < b.first + b.count
    }
    pub fn lists_card(&self, set: CullSet) -> bool {
        self.band(set).card
    }
    fn region_offset(&self, set: CullSet, region: u32) -> u64 {
        let before = match set {
            CullSet::Camera => 0,
            CullSet::OffCamera => self.bands[0].regions(self.stride),
            CullSet::Cascade(i) => {
                self.bands[0].regions(self.stride)
                    + self.bands[1].regions(self.stride)
                    + i * (self.shadow_slots * self.stride + u32::from(self.shadow.card))
            }
        };
        u64::from(self.first + (before + region * self.stride) * self.places) * COPY_BYTES
    }
    /// The byte offset in the list of `set`'s copies that draw the mesh's
    /// `level` ([`Self::lists_level`]), and of those that draw the card.
    fn level_offset(&self, set: CullSet, level: u32) -> u64 {
        self.region_offset(set, level - self.band(set).first)
    }
    pub fn card_offset(&self, set: CullSet) -> u64 {
        let slots = match set {
            CullSet::Cascade(_) => self.shadow_slots,
            _ => self.band(set).count,
        };
        self.region_offset(set, slots)
    }
    /// The byte offsets in the draws buffer of `set`'s indexed draw of
    /// `level` and of its plain (card) draw.
    fn level_draw(&self, set: CullSet, level: u32) -> u64 {
        draw_word(self.item, self.camera_items, set.index(), level) * 4
    }
    fn card_draw(&self, set: CullSet) -> u64 {
        self.level_draw(set, SCATTER_LEVELS as u32)
    }
    /// Its draw's slot among the per-draw args (`per_draw`): the levels'
    /// and the card's, a set ([`OWN_DRAWS`]).
    fn slot(&self, set: CullSet, draw: u32) -> usize {
        (self.item as usize * 2 + set.index() as usize) * OWN_DRAWS + draw as usize
    }
}

/// What the main camera culls with this frame.
pub(crate) struct CullView<'a> {
    /// The jittered view the depth pyramid was drawn with.
    pub view_proj: Mat4,
    pub planes: &'a [Vec4],
    pub cascades: &'a [crate::Cascade],
    /// Only an overlay redrawn for this perspective view can use the
    /// camera as the centre of the receiver ball and clip to today's planes.
    pub clip_receivers: bool,
    pub camera: Vec3,
    /// The frame's pixels.
    pub size: (u32, u32),
    pub pyramid: Option<(&'a wgpu::TextureView, u32)>,
    pub wind: ([crate::foliage::FoliageWind; 2], &'a wgpu::TextureView),
    pub trample: ([f32; 4], &'a wgpu::TextureView),
    /// The renderer's frame, which its counts are read back as.
    pub frame: u64,
    /// Whether the frame's counts were asked for
    /// ([`crate::Renderer::request_culling_counts`]): copied to a readback
    /// only then.
    pub counts: bool,
}

pub(crate) struct ScatterCull {
    pub split_depth: bool,
    pub multi_draw: bool,
    front: Option<Front>,
    /// What a split cull runs besides: the foreground's reduction and the
    /// compaction of what is behind it ([`Self::splits`]).
    split: crate::deferred::Deferred<[wgpu::ComputePipeline; 2]>,
    /// Compiled on the compile workers (deferred.rs) from its creation.
    pipeline: crate::deferred::Deferred<wgpu::ComputePipeline>,
    shared_layout: wgpu::BindGroupLayout,
    chunk_layout: wgpu::BindGroupLayout,
    map_layout: wgpu::BindGroupLayout,
    /// The chunks' copies.
    pool: ChunkPool,
    /// Which scatter last wrote each slot's mesh shares.
    history: HashMap<Slot, (u64, usize)>,
    view: wgpu::Buffer,
    /// The frame's chunks' rows, in the order of their dispatches.
    items: wgpu::Buffer,
    /// What `items` holds, so a frame writes only the blocks that changed.
    items_held: crate::upload::DirtyUpload,
    item_cap: u64,
    /// The copy list in pages, each within the device's binding limit
    /// ([`page_copies`]), with its capacity in copies.
    pages: Vec<(wgpu::Buffer, u64)>,
    /// This frame's level distances ([`lod_distances`]), as planned with.
    lod: [f32; 2],
    shadow_texels: f32,
    pub draws: wgpu::Buffer,
    no_pyramid: wgpu::TextureView,
    white: wgpu::TextureView,
    sampler: wgpu::Sampler,
    /// This frame's chunks: their rows written, their maps, where they
    /// draw from.
    frame: Vec<(Option<crate::TextureHandle>, Culled)>,
    /// This frame's dispatches: their list page, pool page and map, and
    /// their rows (the first, how many).
    dispatches: Vec<Dispatch>,
    /// Each item's draws' args copied after the cull (`Culled::slot`),
    /// which draws read instead of `draws` on WebKit (`indirect_own.rs`);
    /// `None` elsewhere.
    per_draw: Option<crate::indirect_own::OwnArgs>,
    /// This frame's chunks' scatters ([`CullItem::id`], `first_part`), in order.
    owners: Vec<CountOwner>,
    /// The last frame whose chunks were culled ([`Self::finish`]).
    counted: Option<u64>,
    /// Cached density-map bind groups keyed by resolved TextureView.
    map_groups: crate::gpu::bind_cache::BindCache<wgpu::TextureView>,
    /// Cached per-dispatch shared bind groups keyed by `(items, first, count, page, draws, pyramid)`.
    shared_groups: crate::gpu::bind_cache::BindCache<(
        wgpu::Buffer,
        u32,
        u32,
        wgpu::Buffer,
        wgpu::Buffer,
        wgpu::TextureView,
    )>,
    /// The main camera's counts, read back a frame or two after the cull.
    pub(crate) counts: CountReadbacks,
}

#[derive(Clone, Copy)]
struct CountOwner {
    id: u64,
    first_part: bool,
    sets: u32,
}

/// GPU lists before pass-specific chunk rejection. Split cascades list
/// their own meshes and cards; unsplit views use the off-camera list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScatterDrawn {
    pub camera: ScatterList,
    pub off_camera: Option<ScatterList>,
    pub cascades: [Option<ScatterList>; crate::frame::CASCADES],
}

/// Placement counts follow the first part; geometry includes all parts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScatterList {
    /// Its chunks the cull took (in reach; for a scatter drawn only by the
    /// camera, also in its view).
    pub chunks: u32,
    /// The copies placed in them, on the CPU or the GPU.
    pub copies: u32,
    /// Copies with at least one region, counting a crossfade once.
    pub kept: u32,
    /// The copies drawn at each level of detail, finest first, and as the
    /// impostor's card; a copy in the crossfade before the card is in both.
    pub levels: [u32; SCATTER_LEVELS],
    pub cards: u32,
    pub indices: [u64; SCATTER_LEVELS],
    pub card_vertices: u64,
    /// Their triangles: each level's copies times its triangles, and two
    /// a strip of each card.
    pub triangles: u64,
}

impl ScatterList {
    fn add<'a>(&mut self, draw: impl Fn(usize) -> &'a [u32], first_part: bool) {
        for l in 0..SCATTER_LEVELS {
            let args = draw(l);
            let copies = args[1];
            let indices = u64::from(args[0]) * u64::from(copies);
            self.indices[l] += indices;
            self.triangles += indices / 3;
            if first_part {
                self.levels[l] += copies;
            }
        }
        let card = draw(SCATTER_LEVELS);
        self.card_vertices += u64::from(card[0]) * u64::from(card[1]);
        self.triangles += u64::from(card[0].saturating_sub(2)) * u64::from(card[1]);
        if first_part {
            self.chunks += 1;
            self.copies += card[4] & 0xffff;
            self.kept += card[4] >> 16;
            self.cards += card[1];
        }
    }
}

/// The main camera's scattered copies in one frame, counted on the GPU
/// ([`crate::Renderer::scatter_counts`]): by scatter id
/// ([`crate::ScatterDraw::id`]; those the cull took a chunk of, in the
/// order first met), with the frame they were counted in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScatterCounts {
    pub frame: u64,
    pub scatters: Vec<(u64, ScatterDrawn)>,
}

impl ScatterCounts {
    fn read(frame: u64, owners: &[CountOwner], words: &[u32]) -> ScatterCounts {
        let mut scatters: Vec<(u64, ScatterDrawn)> = Vec::new();
        for (item, owner) in owners.iter().enumerate() {
            let id = owner.id;
            let at = match scatters.iter().position(|(i, _)| *i == id) {
                Some(at) => at,
                None => {
                    scatters.push((id, ScatterDrawn::default()));
                    scatters.len() - 1
                }
            };
            let s = &mut scatters[at].1;
            // Unwritten slots may still contain counts from an older frame.
            for i in 0..owner.sets as usize {
                let list = match i {
                    0 => &mut s.camera,
                    1 => s.off_camera.get_or_insert_default(),
                    _ => s.cascades[i - 2].get_or_insert_default(),
                };
                list.add(
                    |level| {
                        let at = draw_word(item as u32, owners.len() as u32, i as u32, level as u32)
                            as usize;
                        &words[at..at + 5]
                    },
                    owner.first_part,
                );
            }
        }
        ScatterCounts { frame, scatters }
    }
}

/// The readbacks of the draws' counts ([`ScatterCounts`]), as `oit.rs`'s
/// of its overflow: copied after the cull, mapped after the frame's
/// submit, read when they land; the newest kept.
#[derive(Default)]
pub(crate) struct CountReadbacks {
    slots: Vec<CountReadback>,
    pub latest: Option<ScatterCounts>,
}

struct CountReadback {
    buffer: wgpu::Buffer,
    mapped: std::sync::Arc<std::sync::Mutex<Option<bool>>>,
    /// The frame copied into it and its chunks' scatters, until it is read.
    copied: Option<(u64, Vec<CountOwner>)>,
    /// Copied into this frame, not yet mapped.
    unmapped: bool,
}

/// One dispatch of the cull: the chunks of rows `first..first + count`,
/// which share a page of the list and of the pool and a density map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Dispatch {
    list: u32,
    pool: u32,
    map: Option<crate::TextureHandle>,
    first: u32,
    count: u32,
}

/// The workgroups one dispatch may have along x (WebGPU's least limit).
const MAX_DISPATCH_CHUNKS: u32 = 65_535;

/// The dispatches for chunks of `keys` (each one's list page, pool page
/// and map): each key's chunks together in the order first met, in their
/// own order within it. Answers the dispatches, their rows given in turn,
/// and each chunk's row.
fn dispatches(keys: &[(u32, u32, Option<crate::TextureHandle>)]) -> (Vec<Dispatch>, Vec<u32>) {
    let mut out: Vec<Dispatch> = Vec::new();
    let mut members: Vec<Vec<usize>> = Vec::new();
    for (k, &(list, pool, map)) in keys.iter().enumerate() {
        match out
            .iter()
            .position(|d| (d.list, d.pool, d.map) == (list, pool, map))
        {
            Some(i) => members[i].push(k),
            None => {
                out.push(Dispatch {
                    list,
                    pool,
                    map,
                    first: 0,
                    count: 0,
                });
                members.push(vec![k]);
            }
        }
    }
    let mut rows = vec![0u32; keys.len()];
    let mut split = Vec::with_capacity(out.len());
    let mut next = 0u32;
    for (d, chunks) in out.iter().zip(&members) {
        for part in chunks.chunks(MAX_DISPATCH_CHUNKS as usize) {
            for &k in part {
                rows[k] = next;
                next += 1;
            }
            split.push(Dispatch {
                first: next - part.len() as u32,
                count: part.len() as u32,
                ..*d
            });
        }
    }
    (split, rows)
}

/// Readbacks in flight at most: a frame's that finds none free is not read.
const COUNT_READBACKS: usize = 3;

impl CountReadbacks {
    /// Copies the first `owners.len()` chunks' draws into a free readback.
    fn copy(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        draws: &wgpu::Buffer,
        frame: u64,
        owners: &[CountOwner],
    ) {
        let bytes = owners.len() as u64 * DRAW_WORDS * 4;
        if bytes == 0 {
            if self.latest.as_ref().is_none_or(|l| l.frame < frame) {
                self.latest = Some(ScatterCounts::read(frame, owners, &[]));
            }
            return;
        }
        let free = self.slots.iter().position(|r| r.copied.is_none());
        let slot = match free {
            Some(i) if self.slots[i].buffer.size() >= bytes => i,
            Some(i) => {
                self.slots[i].buffer = Self::buffer(device, bytes);
                i
            }
            None if self.slots.len() < COUNT_READBACKS => {
                self.slots.push(CountReadback {
                    buffer: Self::buffer(device, bytes),
                    mapped: Default::default(),
                    copied: None,
                    unmapped: false,
                });
                self.slots.len() - 1
            }
            None => return,
        };
        let r = &mut self.slots[slot];
        encoder.copy_buffer_to_buffer(draws, 0, &r.buffer, 0, bytes);
        r.copied = Some((frame, owners.to_vec()));
        r.unmapped = true;
    }

    fn buffer(device: &wgpu::Device, bytes: u64) -> wgpu::Buffer {
        crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("scatter cull counts"),
                size: bytes.next_power_of_two(),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            },
        )
    }

    fn after_submit(&mut self) {
        for r in &mut self.slots {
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

    fn poll(&mut self) {
        for r in &mut self.slots {
            if r.unmapped {
                continue;
            }
            let Some((frame, owners)) = &r.copied else {
                continue;
            };
            match r.mapped.lock().unwrap_or_else(|e| e.into_inner()).take() {
                None => continue,
                Some(true) => {
                    let bytes = owners.len() as u64 * DRAW_WORDS * 4;
                    let counts = r.buffer.slice(..bytes).get_mapped_range().ok().map(|data| {
                        ScatterCounts::read(*frame, owners, bytemuck::cast_slice(&data))
                    });
                    r.buffer.unmap();
                    if let Some(c) = counts
                        && self.latest.as_ref().is_none_or(|l| l.frame < c.frame)
                    {
                        self.latest = Some(c);
                    }
                }
                Some(false) => {}
            }
            r.copied = None;
        }
    }
}

fn texture_1x1(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    data: &[u8],
) -> wgpu::TextureView {
    use wgpu::util::DeviceExt;
    device
        .create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("scatter cull"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            data,
        )
        .create_view(&Default::default())
}

struct Front {
    snapshot: wgpu::TextureView,
    reduce_layout: wgpu::BindGroupLayout,
    group_cache: std::cell::RefCell<
        crate::gpu::bind_cache::SingleBindCache<(wgpu::TextureView, wgpu::TextureView)>,
    >,
    groups: Vec<wgpu::BindGroup>,
}

impl ScatterCull {
    pub(crate) fn memory(&self) -> [u64; 4] {
        [
            self.pool.pages.iter().map(|p| p.0.size()).sum(),
            self.pages.iter().map(|p| p.0.size()).sum(),
            self.items.size() + self.view.size(),
            self.draws.size()
                + self
                    .counts
                    .slots
                    .iter()
                    .map(|s| s.buffer.size())
                    .sum::<u64>(),
        ]
    }

    fn forget_bindings(&mut self) {
        self.shared_groups.clear();
        if let Some(front) = &mut self.front {
            front.groups.clear();
        }
    }

    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue, per_draw: bool) -> ScatterCull {
        let cs = wgpu::ShaderStages::COMPUTE;
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: cs,
            ty,
            count: None,
        };
        let buffer = |ty, dynamic| wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: dynamic,
            min_binding_size: None,
        };
        let rw = wgpu::BufferBindingType::Storage { read_only: false };
        let field = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let shared_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scatter cull"),
            entries: &[
                entry(0, buffer(wgpu::BufferBindingType::Uniform, false)),
                entry(
                    1,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(ITEM_SLOT),
                    },
                ),
                entry(2, buffer(rw, false)),
                entry(3, buffer(rw, false)),
                entry(4, field),
                entry(5, field),
                entry(6, field),
            ],
        });
        let chunk_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scatter cull chunk"),
            entries: &[entry(0, buffer(rw, false))],
        });
        let map_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scatter cull map"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("scatter cull"),
                source: wgpu::ShaderSource::Wgsl(source().into()),
            },
        );
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scatter cull"),
            bind_group_layouts: &[Some(&shared_layout), Some(&chunk_layout), Some(&map_layout)],
            immediate_size: 0,
        });
        let pipeline = crate::deferred::Deferred::anywhere({
            let device = device.clone();
            move || {
                crate::traffic::create_compute_pipeline(
                    &device,
                    &wgpu::ComputePipelineDescriptor {
                        label: Some("scatter cull"),
                        layout: Some(&layout),
                        module: &module,
                        entry_point: Some("cull"),
                        compilation_options: Default::default(),
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            }
        });
        let split = crate::deferred::Deferred::anywhere({
            let (device, shared) = (device.clone(), shared_layout.clone());
            move || {
                let make = |name, src: String, layout| {
                    let module = crate::gpu::shader_module(
                        &device,
                        wgpu::ShaderModuleDescriptor {
                            label: Some(name),
                            source: wgpu::ShaderSource::Wgsl(src.into()),
                        },
                    );
                    crate::traffic::create_compute_pipeline(
                        &device,
                        &wgpu::ComputePipelineDescriptor {
                            label: Some(name),
                            layout,
                            module: &module,
                            entry_point: Some(name),
                            compilation_options: Default::default(),
                            cache: crate::pipeline_cache::of(&device).as_ref(),
                        },
                    )
                };
                let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("scatter behind"),
                    bind_group_layouts: &[Some(&shared)],
                    immediate_size: 0,
                });
                [
                    make("snapshot_front", wgsl!("scatter_front.wgsl").into(), None),
                    make("behind", source(), Some(&layout)),
                ]
            }
        });
        let make = |label, size, usage| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size,
                    usage,
                    mapped_at_creation: false,
                },
            )
        };
        let uniform = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        ScatterCull {
            pipeline,
            multi_draw: !per_draw
                && device.features().contains(
                    wgpu::Features::INDIRECT_FIRST_INSTANCE
                        | wgpu::Features::MULTI_DRAW_INDIRECT_COUNT,
                ),
            split_depth: false,
            front: None,
            split,
            view: make(
                "scatter cull view",
                std::mem::size_of::<ViewGpu>() as u64,
                uniform,
            ),
            items: make("scatter cull items", ITEM_SLOT * 64, Self::items_usage()),
            items_held: Default::default(),
            item_cap: 64,
            pages: Vec::new(),
            lod: [0.0; 2],
            shadow_texels: 0.0,
            draws: make(
                "scatter cull draws",
                DRAW_WORDS * 4 * 64,
                Self::draws_usage(),
            ),
            shared_layout,
            chunk_layout,
            map_layout,
            pool: ChunkPool {
                pages: Vec::new(),
                runs: Default::default(),
            },
            history: HashMap::new(),
            no_pyramid: texture_1x1(device, queue, wgpu::TextureFormat::R32Float, &[0; 4]),
            white: texture_1x1(device, queue, wgpu::TextureFormat::Rgba8Unorm, &[255; 4]),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("scatter cull map"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            frame: Vec::new(),
            dispatches: Vec::new(),
            per_draw: per_draw.then(Default::default),
            owners: Vec::new(),
            counted: None,
            map_groups: crate::gpu::bind_cache::BindCache::new(4),
            shared_groups: crate::gpu::bind_cache::BindCache::new(4),
            counts: CountReadbacks::default(),
        }
    }

    /// The list page `at` draws from.
    pub fn list(&self, at: &Culled) -> &wgpu::Buffer {
        &self.pages[at.page as usize].0
    }

    fn items_usage() -> wgpu::BufferUsages {
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST
    }

    fn list_usage() -> wgpu::BufferUsages {
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::VERTEX
    }

    fn draws_usage() -> wgpu::BufferUsages {
        // COPY_SRC: copied to each draw's own args on WebKit (`per_draw`).
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_SRC
    }

    /// Whether its pipeline is ready (asked for when not yet:
    /// gpu/deferred.rs).
    pub(crate) fn ready(&self) -> bool {
        self.pipeline.ready().is_some()
    }

    /// Whether a cull can be split; asks for what that takes. It only saves
    /// drawing, so a frame that does not wait draws unsplit until then.
    pub(crate) fn splits(&self) -> bool {
        self.split.ahead() || crate::deferred::waits()
    }

    /// Whether each sun cascade gets its own lists, levels chosen by its
    /// texels (WebKit's per-draw args keep the one shared off-camera set).
    pub(crate) fn splits_cascades(&self) -> bool {
        self.per_draw.is_none()
    }

    /// Asks for its pipeline ahead of the first chunk it culls.
    pub(crate) fn start(&self) {
        crate::deferred::Start::start(&self.pipeline);
    }

    /// A free slot of the pool for a chunk's copies, a page added when
    /// every one is taken.
    pub(crate) fn alloc(&mut self, device: &wgpu::Device) -> Slot {
        let pages = &mut self.pool.pages;
        if let Some(page) = pages.iter().position(|p| !p.2.is_empty()) {
            let index = pages[page].2.pop().expect("a free slot");
            return Slot {
                page: page as u32,
                index,
                ..Slot::default()
            };
        }
        let slots = ChunkPool::page_slots(pages.len(), &device.limits());
        let buffer = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("scatter chunks"),
                size: slots * SLOT_BYTES,
                usage: wgpu::BufferUsages::VERTEX
                    | wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::INDIRECT
                    | wgpu::BufferUsages::COPY_SRC
                    | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scatter cull chunks"),
            layout: &self.chunk_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        // The lowest slot on top, taken first.
        let free: Vec<u32> = (1..slots as u32).rev().collect();
        pages.push((buffer, group, free));
        Slot {
            page: pages.len() as u32 - 1,
            index: 0,
            ..Slot::default()
        }
    }

    pub(crate) fn alloc_instances(&mut self, device: &wgpu::Device, count: u32) -> Slot {
        let stride = count.next_power_of_two();
        let class = (MAX_CHUNK_COPIES / stride).ilog2() as usize;
        if class == 0 {
            return self.alloc(device);
        }
        if let Some(slot) = self.pool.runs[class].pop() {
            return slot;
        }
        let slot = Slot {
            class: class as u8,
            ..self.alloc(device)
        };
        self.pool.runs[class].extend((1..MAX_CHUNK_COPIES / stride).rev().map(|i| Slot {
            first: (i * stride) as u16,
            ..slot
        }));
        slot
    }

    /// Gives a chunk's slot back once nothing draws it.
    pub(crate) fn free(&mut self, slot: Slot) {
        self.history.remove(&slot);
        if slot.class == 0 {
            self.pool.pages[slot.page as usize].2.push(slot.index);
        } else {
            self.pool.runs[slot.class as usize].push(slot);
        }
    }

    /// The page `slot` is in.
    pub(crate) fn chunks(&self, slot: Slot) -> &wgpu::Buffer {
        &self.pool.pages[slot.page as usize].0
    }

    /// Plans this frame's chunks, in order: their uniform rows, the list
    /// and draws sized for them. Answers where each draws from.
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        items: &[CullItem],
        (view_proj, height, bias, pixels): (Mat4, u32, f32, f32),
    ) -> Vec<Culled> {
        self.frame.clear();
        self.dispatches.clear();
        let camera = &items[..items.partition_point(|i| i.probe.is_none())];
        self.split_depth = self.per_draw.is_none()
            && view_proj.row(3).truncate().is_normalized()
            && camera
                .iter()
                .filter(|i| i.card && i.rest[0][3] > 0.)
                .map(|i| i.copies as u64)
                .sum::<u64>()
                >= 128;
        self.owners.clear();
        // Restart all parts together if one was just streamed in.
        let mut reset = HashSet::new();
        for i in camera.iter().filter(|i| i.card_from > 0.0) {
            if self.history.get(&i.slot) != Some(&(i.id, i.cell.0)) {
                reset.insert(i.cell);
            }
        }
        self.history.clear();
        let n = items.len() as u64;
        if n == 0 {
            self.forget_bindings();
            self.pages.clear();
            return Vec::new();
        }
        // Started once a scene has a scatter (`Self::start`), here at the
        // latest: made with every renderer, it took a compile worker for
        // 0.2 to 0.35 s of every first frame (lavapipe), scattered copies
        // or not.
        crate::deferred::Start::start(&self.pipeline);
        if let Some(own) = &mut self.per_draw {
            own.ensure(device, 2 * OWN_DRAWS * n as usize);
        }
        let make = |label, size, usage| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size,
                    usage,
                    mapped_at_creation: false,
                },
            )
        };
        if self.item_cap < n {
            self.forget_bindings();
            self.item_cap = headroom(n);
            self.items = make(
                "scatter cull items",
                ITEM_SLOT * self.item_cap,
                Self::items_usage(),
            );
            self.items_held.invalidate();
            self.draws = make(
                "scatter cull draws",
                DRAW_WORDS * 4 * self.item_cap,
                Self::draws_usage(),
            );
        }
        self.lod = lod_distances(view_proj, height, bias, pixels);
        self.shadow_texels = if bias > 0.0 { pixels / bias } else { 0.0 };
        let bands: Vec<[Band; 2]> = items.iter().map(|i| i.bands(self.lod)).collect();
        // WebKit needs an individual buffer and copy per indirect draw.
        // Retain its shared off-camera list rather than multiplying those.
        let split = self.splits_cascades();
        let cascades = |k: usize| if split { items[k].cascades } else { 0 };
        // The fitted light boxes arrive at encode time. A camera band can
        // exclude a mesh level (or the card) that the light needs.
        let shadow = |k: usize| Band {
            first: 0,
            count: items[k].levels(),
            card: items[k].card,
        };
        // A cascade chooses one mesh level per copy, with no mesh fade.
        // Indirect first_instance lets the GPU pack those levels together.
        // Keep the card separate: it can fade against the mesh.
        let packed = self.multi_draw;
        let shadow_slots = |k: usize| if packed { 1 } else { items[k].levels() };
        let stride = |k: usize| 1 + u32::from(items[k].root_motion.is_some());
        let span = |k: usize| {
            let step = stride(k);
            items[k].places()
                * (bands[k][0].regions(step)
                    + bands[k][1].regions(step)
                    + cascades(k) * (shadow_slots(k) * step + u32::from(items[k].card)))
        };
        let limit = page_copies(&device.limits());
        let (placed, used) = paginate((0..items.len()).map(|k| u64::from(span(k))), limit);
        if self.pages.len() > used.len() {
            self.forget_bindings();
            self.pages.truncate(used.len());
        }
        for (p, &need) in used.iter().enumerate() {
            let need = need.max(1);
            if self
                .pages
                .get(p)
                .is_some_and(|&(_, cap)| cap >= need && cap <= (need * 4).max(65536))
            {
                continue;
            }
            self.forget_bindings();
            let cap = headroom(need).min(limit);
            let page = make("scatter cull list", cap * COPY_BYTES, Self::list_usage());
            match self.pages.get_mut(p) {
                Some(slot) => *slot = (page, cap),
                None => self.pages.push((page, cap)),
            }
        }
        let keys: Vec<_> = (items.iter().zip(&placed))
            .map(|(i, &(page, _))| (page, i.slot.page, i.density_map))
            .collect();
        let (dispatches, row_of) = dispatches(&keys);
        self.dispatches = dispatches;
        let mut rows = vec![0u8; (ITEM_SLOT * n) as usize];
        let mut out = Vec::with_capacity(items.len());
        for (k, i) in items.iter().enumerate() {
            let (page, first) = placed[k];
            let history = if i.card_from > 0.0 && i.probe.is_none() {
                let old = self.history.insert(i.slot, (i.id, i.cell.0));
                debug_assert!(old.is_none());
                if reset.contains(&i.cell) { 1 } else { 2 }
            } else {
                0
            };
            // Density reads only xz. Use the y row for the probe eye and
            // one-based face (zero for a shared list) or, for the camera,
            // the chunk's bounds; w for terrain motion.
            let mut to_terrain = i.to_terrain.to_cols_array_2d();
            let y = i.probe.map_or(i.bounds, |(probe, face)| {
                probe.truncate().extend(face.map_or(0., |f| (f + 1) as f32))
            });
            for (column, value) in to_terrain.iter_mut().zip(y.to_array()) {
                column[1] = value;
            }
            if let Some(moved) = i.root_motion {
                for (column, delta) in to_terrain.iter_mut().zip(moved) {
                    column[3] = delta;
                }
            }
            let gpu = ItemGpu {
                to_terrain,
                item: [
                    first,
                    i.places(),
                    k as u32,
                    u32::from(i.density_map.is_some()),
                ],
                index_count: i.index_count,
                placed: u32::from(i.placed),
                extent: i.extent.to_array(),
                shape: [i.radius, i.moves, i.distance, i.card_from.max(0.0)],
                counts: i.levels.map(|l| l.map_or(0, |l| l.0)),
                errors: i.levels.map(|l| l.map_or(0.0, |l| l.1)),
                bins: [
                    i.places(),
                    i.levels(),
                    u32::from(bands[k][0].card)
                        | (u32::from(i.card) << 1)
                        | (u32::from(i.redrawn) << 2)
                        | (bands[k][0].bits() << 8)
                        | (bands[k][1].bits() << 16),
                    i.sets(),
                ],
                source: [
                    (i.slot.offset() / 16) as u32,
                    history,
                    cascades(k),
                    stride(k),
                ],
                offset: i.offset.extend(i.probe.map_or(0., |(p, _)| p.w)).to_array(),
                root: i.root,
                sphere: i.sphere,
                rest: i.rest,
            };
            let at = row_of[k] as usize * ITEM_SLOT as usize;
            rows[at..at + std::mem::size_of::<ItemGpu>()].copy_from_slice(bytemuck::bytes_of(&gpu));
            let culled = Culled {
                item: k as u32,
                camera_items: camera.len() as u32,
                page,
                first,
                places: i.places(),
                stride: stride(k),
                bands: bands[k],
                shadow: shadow(k),
                shadow_slots: shadow_slots(k),
                sets: i.sets(),
                cascades: cascades(k),
            };
            out.push(culled);
            if k < camera.len() {
                self.owners.push(CountOwner {
                    id: i.id,
                    first_part: i.first_part,
                    sets: culled.sets + culled.cascades,
                });
            }
            self.frame.push((i.density_map, culled));
        }
        self.items_held.write_all(queue, &self.items, &rows);
        out
    }

    /// Snapshot this frame's foreground and compact the remaining camera lists.
    pub(crate) fn foreground(
        &self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        depth: &wgpu::TextureView,
    ) -> &wgpu::TextureView {
        let front = self.front.as_ref().unwrap();
        let bg = front
            .group_cache
            .borrow_mut()
            .get_or_insert_with((depth.clone(), front.snapshot.clone()), || {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("scatter foreground"),
                    layout: &front.reduce_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(depth),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&front.snapshot),
                        },
                    ],
                })
            })
            .clone();
        let size = front.snapshot.texture().size();
        let mut p = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("scatter foreground"),
            timestamp_writes: None,
        });
        let [reduce, compact] = self.split.wait();
        p.set_pipeline(reduce);
        p.set_bind_group(0, &bg, &[]);
        // scatter_front.wgsl writes 13 by 5 tiles of four pixels per axis.
        p.dispatch_workgroups(size.width.div_ceil(52), size.height.div_ceil(20), 1);
        p.set_pipeline(compact);
        for (d, g) in self.dispatches.iter().zip(&front.groups) {
            p.set_bind_group(0, g, &[]);
            p.dispatch_workgroups(d.count, 1, 1);
        }
        drop(p);
        for r in &self.counts.slots {
            if r.unmapped && r.copied.as_ref().map(|x| x.0) == self.counted {
                encoder.copy_buffer_to_buffer(
                    &self.draws,
                    0,
                    &r.buffer,
                    0,
                    self.owners.len() as u64 * DRAW_WORDS * 4,
                );
            }
        }
        &front.snapshot
    }

    /// Culls this frame's chunks, as [`Self::prepare`] planned them, into
    /// the list and the draws.
    pub(crate) fn encode<'t>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut crate::Encoder,
        view: &CullView,
        textures: &dyn Fn(crate::TextureHandle) -> Option<&'t wgpu::TextureView>,
    ) {
        if self.frame.is_empty() {
            // Nothing culled: nothing drawn, without a readback.
            self.counts.latest = Some(ScatterCounts {
                frame: view.frame,
                scatters: Vec::new(),
            });
            return;
        }
        let gpu = ViewGpu {
            view_proj: view.view_proj.to_cols_array_2d(),
            planes: std::array::from_fn(|i| {
                view.planes.get(i).copied().unwrap_or(Vec4::ZERO).to_array()
            }),
            camera: view.camera.extend(f32::from(self.multi_draw)).to_array(),
            sizes: [
                view.size.0.max(1),
                view.size.1.max(1),
                view.pyramid.map_or(0, |p| p.1),
                self.owners.len() as u32,
            ],
            lod: [self.lod[0], self.lod[1], CARD_HOLD, OFF_CAMERA_COARSER],
            wind: view.wind.0,
            trample: view.trample.0,
            shadow_error: std::array::from_fn(|i| {
                view.cascades
                    .get(i)
                    .map_or(0.0, |c| c.normal_offset * self.shadow_texels)
            }),
            cascades: std::array::from_fn(|i| {
                let mut planes = [[0.; 4]; 12];
                if let Some(c) = view.cascades.get(i) {
                    for (out, p) in planes.iter_mut().zip(c.seen.planes()) {
                        *out = p.to_array();
                    }
                }
                planes
            }),
            across: std::array::from_fn(|i| view.cascades.get(i).map_or(0.0, |c| c.across)),
            receivers: std::array::from_fn(|i| {
                view.cascades
                    .get(i)
                    .filter(|_| view.clip_receivers)
                    .map_or(0.0, |c| c.split_far)
            }),
        };
        crate::traffic::write_buffer(queue, &self.view, 0, bytemuck::bytes_of(&gpu));
        self.map_groups.begin_frame();
        self.shared_groups.begin_frame();
        if self.split_depth {
            let size = wgpu::Extent3d {
                width: gpu.sizes[0],
                height: gpu.sizes[1],
                depth_or_array_layers: 1,
            };
            let snapshot = || {
                device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some("scatter foreground"),
                        size,
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rg32Float,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING
                            | wgpu::TextureUsages::STORAGE_BINDING,
                        view_formats: &[],
                        texture_binding_view_dimension: None,
                    })
                    .create_view(&Default::default())
            };
            let front = self.front.get_or_insert_with(|| {
                let reduce_layout = self.split.wait()[0].get_bind_group_layout(0);
                Front {
                    snapshot: snapshot(),
                    reduce_layout,
                    group_cache: Default::default(),
                    groups: Vec::new(),
                }
            });
            if front.snapshot.texture().size() != size {
                front.snapshot = snapshot();
                front.group_cache.get_mut().clear();
            }
            front.groups.clear();
        }
        let pyramid_view = view.pyramid.map_or(&self.no_pyramid, |p| p.0);
        let shared_layout = &self.shared_layout;
        let view_buf = &self.view;
        let items_buf = &self.items;
        let draws_buf = &self.draws;
        let pages = &self.pages;
        let map_layout = &self.map_layout;
        let white = &self.white;
        let sampler = &self.sampler;
        // Fetch or build cached bind groups for each dispatch (0 creates in steady state).
        let mut shared_bgs: Vec<wgpu::BindGroup> = Vec::with_capacity(self.dispatches.len());
        let mut map_bgs: Vec<wgpu::BindGroup> = Vec::with_capacity(self.dispatches.len());
        for d in &self.dispatches {
            let page_buf = &pages[d.list as usize].0;
            let mut bind = |pyramid_view: &wgpu::TextureView| {
                let shared_key = (
                    items_buf.clone(),
                    d.first,
                    d.count,
                    page_buf.clone(),
                    draws_buf.clone(),
                    pyramid_view.clone(),
                );
                self.shared_groups
                    .get_or_insert_with(shared_key, || {
                        device.create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some("scatter cull"),
                            layout: shared_layout,
                            entries: &[
                                wgpu::BindGroupEntry {
                                    binding: 0,
                                    resource: view_buf.as_entire_binding(),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 1,
                                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                        buffer: items_buf,
                                        offset: u64::from(d.first) * ITEM_SLOT,
                                        size: wgpu::BufferSize::new(u64::from(d.count) * ITEM_SLOT),
                                    }),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 2,
                                    resource: page_buf.as_entire_binding(),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 3,
                                    resource: draws_buf.as_entire_binding(),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 4,
                                    resource: wgpu::BindingResource::TextureView(pyramid_view),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 5,
                                    resource: wgpu::BindingResource::TextureView(view.wind.1),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 6,
                                    resource: wgpu::BindingResource::TextureView(view.trample.1),
                                },
                            ],
                        })
                    })
                    .clone()
            };
            shared_bgs.push(bind(pyramid_view));
            if self.split_depth
                && let Some(front) = &mut self.front
            {
                front.groups.push(bind(&front.snapshot));
            }
            let mview = d.map.and_then(textures).unwrap_or(white);
            let mg = self
                .map_groups
                .get_or_insert_with(mview.clone(), || {
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("scatter cull map"),
                        layout: map_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(mview),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::Sampler(sampler),
                            },
                        ],
                    })
                })
                .clone();
            map_bgs.push(mg);
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("scatter cull"),
            timestamp_writes: None,
        });
        pass.set_pipeline(self.pipeline.wait());
        for ((d, shared), map) in self.dispatches.iter().zip(&shared_bgs).zip(&map_bgs) {
            pass.set_bind_group(0, shared, &[]);
            pass.set_bind_group(1, &self.pool.pages[d.pool as usize].1, &[]);
            pass.set_bind_group(2, map, &[]);
            pass.dispatch_workgroups(d.count, 1, 1);
        }
        drop(pass);
        if let Some(own) = &self.per_draw {
            for (_, at) in &self.frame {
                for set in [CullSet::Camera, CullSet::OffCamera] {
                    if !at.has(set) {
                        continue;
                    }
                    for l in (0..SCATTER_LEVELS as u32).filter(|&l| at.lists_level(set, l)) {
                        let from = at.level_draw(set, l);
                        own.copy(encoder, &self.draws, from, at.slot(set, l), 20);
                    }
                    if at.lists_card(set) {
                        let from = at.card_draw(set);
                        own.copy(
                            encoder,
                            &self.draws,
                            from,
                            at.slot(set, SCATTER_LEVELS as u32),
                            16,
                        );
                    }
                }
            }
        }
        self.counted = Some(view.frame);
        if view.counts {
            self.counts
                .copy(device, encoder, &self.draws, view.frame, &self.owners);
        }
    }

    /// Natively: the last frame culled's counts, read now (blocking),
    /// copied from its draws when the frame asked for none.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn finish(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let Some(frame) = self.counted else { return };
        if self
            .counts
            .latest
            .as_ref()
            .is_some_and(|l| l.frame >= frame)
        {
            return;
        }
        if !self
            .counts
            .slots
            .iter()
            .any(|r| r.copied.as_ref().is_some_and(|c| c.0 == frame))
        {
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("scatter cull counts"),
            });
            self.counts
                .copy(device, &mut encoder, &self.draws, frame, &self.owners);
            queue.submit(Some(encoder.finish()));
            self.counts.after_submit();
        }
        while self.counts.slots.iter().any(|r| {
            r.copied.as_ref().is_some_and(|c| c.0 == frame)
                && r.mapped.lock().unwrap_or_else(|e| e.into_inner()).is_none()
        }) {
            if crate::traffic::poll(device, wgpu::PollType::wait_indefinitely()).is_err() {
                return;
            }
        }
        self.counts.poll();
    }

    /// After the frame's submit: maps the counts the cull copied.
    pub(crate) fn after_submit(&mut self) {
        self.counts.after_submit();
    }

    /// Reads the counts that have landed: the newest is kept
    /// ([`crate::Renderer::scatter_counts`]).
    pub(crate) fn poll_counts(&mut self) {
        self.counts.poll();
    }

    /// Instance offset, indirect buffer and argument offset.
    pub fn level_args(&self, at: &Culled, set: CullSet, level: u32) -> (u64, &wgpu::Buffer, u64) {
        let mut from = at.level_offset(set, level);
        if self.multi_draw {
            // A rooted instance spans two transforms. The shader writes the
            // whole strides to first_instance; bind only the remainder.
            from %= u64::from(at.stride) * COPY_BYTES;
        }
        let args = at.level_draw(set, level);
        match &self.per_draw {
            Some(own) => (from, own.get(at.slot(set, level)), 0),
            None => (from, &self.draws, args),
        }
    }

    /// [`Self::level_args`] of `at`'s plain (card) draw.
    pub fn card_args(&self, at: &Culled, set: CullSet) -> (&wgpu::Buffer, u64) {
        match &self.per_draw {
            Some(own) => (own.get(at.slot(set, SCATTER_LEVELS as u32)), 0),
            None => (&self.draws, at.card_draw(set)),
        }
    }
}

/// [`crate::lod::pixel_distance`] over each set's pixels of error: the metres of
/// distance per metre of a level's error past which the set draws it.
/// `pixels` is the error the main camera's passes may show (the
/// vegetation budget's `lod_pixels`, as the impostor's switch), the
/// passes off it [`OFF_CAMERA_COARSER`] times that. `bias` is the
/// scene's ([`crate::RenderScene::lod_bias`]): 2 keeps a level twice as
/// far, 0 draws the mesh alone.
fn lod_distances(view_proj: Mat4, height: u32, bias: f32, pixels: f32) -> [f32; 2] {
    if bias <= 0.0 {
        return [1e30; 2];
    }
    let d = crate::lod::pixel_distance(view_proj, height) * bias;
    let pixels = pixels.max(1e-3);
    [d / pixels, d / (pixels * OFF_CAMERA_COARSER)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scatter_list_add_handles_short_card_strip() {
        let zeros = [0u32; 5];
        let mut list = ScatterList::default();
        list.add(|_| &zeros, true);
        assert_eq!(list.card_vertices, 0);
        assert_eq!(list.triangles, 0);
        assert_eq!(list.chunks, 1);

        let degenerate = [1u32, 4, 0, 0, 0];
        let mut list = ScatterList::default();
        list.add(
            |i| {
                if i == SCATTER_LEVELS {
                    &degenerate
                } else {
                    &zeros
                }
            },
            true,
        );
        assert_eq!(list.card_vertices, 4);
        assert_eq!(list.triangles, 0);

        let quad = [4u32, 3, 0, 0, (2 << 16) | 7];
        let mut list = ScatterList::default();
        list.add(|i| if i == SCATTER_LEVELS { &quad } else { &zeros }, true);
        assert_eq!(list.card_vertices, 12);
        assert_eq!(list.triangles, 6);
        assert_eq!(list.chunks, 1);
        assert_eq!(list.copies, 7);
        assert_eq!(list.kept, 2);
        assert_eq!(list.cards, 3);

        list.add(|i| if i == SCATTER_LEVELS { &quad } else { &zeros }, false);
        assert_eq!(list.card_vertices, 24);
        assert_eq!(list.triangles, 12);
        assert_eq!(list.chunks, 1);
        assert_eq!(list.copies, 7);
        assert_eq!(list.kept, 2);
        assert_eq!(list.cards, 3);
    }
}
