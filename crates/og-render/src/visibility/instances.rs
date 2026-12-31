//! The frame's instance list, kept across frames: the submitted instances
//! stably sorted into (mesh, material, caster) runs, each sorted instance's
//! world bounding sphere and its transform as the GPU reads it.
//!
//! A scene usually submits the same instances in the same order frame after
//! frame, most of them where they were. So the sort is redone only when the
//! submission's (mesh, material, caster) sequence or a drawn mesh's bounds changed,
//! and a sphere and GPU transform are recomputed only for the instances
//! whose transform changed (compared bit for bit). An instance whose
//! transform mirrors its mesh ([`mirrors`]) is in a run of its own, drawn
//! with the other winding as the front; one that starts or stops mirroring
//! sorts the instances again. Everything kept is what
//! a fresh build computes, by the same operations, so a frame is the same
//! whether it was built fresh or from the last one.

use super::models::{Models, unseen};
use crate::{Instance, RenderError, RenderScene};
use glam::{Mat4, Vec3};

/// Maximum foliage sway amplitude packed into [`GpuTransform::meta_bits`]
/// (`[16..24]` unorm8, `0..=255 -> 0.0..=4.0`).
pub(crate) const SWAY_MAX: f32 = 4.0;

/// Bit 24 of [`GpuTransform::meta_bits`]: set when the instance does NOT
/// receive shadows (`0` = receives shadows, keeping zero-initialized identity).
pub(crate) const NO_RECEIVE_SHADOWS_BIT: u32 = 1 << 24;

/// An instance as the GPU reads it, 64 bytes: the x, y and z of its
/// transform's four columns (`instance.wgsl` `instance_matrix`; their w is
/// taken as (0, 0, 0, 1): an instance's transform is affine), followed by
/// four lossless integer-packed `u32` words (`InstanceFxIn` `look: vec4<u32>`):
/// - `meta_bits`: `[0..16]` array-map layer + 1 (`0` = material default),
///   `[16..24]` foliage sway (`unorm8` over `0..=4.0`), `[24]` no-receive-shadows
///   flag (`0` = receives shadows, `1` = unshadowed), `[25..29]`
///   [`crate::InstanceFx::seam`], `[29..32]` [`crate::InstanceFx::join`].
/// - `fx_packed`: `[0..8]` flash amount (`unorm8`, full 8-bit precision even
///   during fade), `[8..16]` outline group (`0` = none, `1..=255`), `[16..24]`
///   hidden fade steps (`0..=255`), `[24]` cross-fade out flag, `[25..28]`
///   sightlines, `[28..32]` the step of the noise it dissolves by.
/// - `flash_rgb`: flash colour `8:8:8` in low 24 bits, or without a flash
///   [`crate::InstanceFx::lit`]; above, the low byte of
///   [`crate::InstanceFx::worn`].
/// - `tint_rgb`: tint distance from white `8:8:8` in low 24 bits (`0` = white);
///   above, the high byte of [`crate::InstanceFx::worn`].
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct GpuTransform {
    pub columns: [[f32; 3]; 4],
    pub meta_bits: u32,
    pub fx_packed: u32,
    pub flash_rgb: u32,
    pub tint_rgb: u32,
}

const _: () = assert!(std::mem::size_of::<GpuTransform>() == 64);

/// Packs an instance's look (`fx_packed`, `flash_rgb`, `tint_rgb`) into three
/// lossless `u32` words (`pbr.wgsl` `InstanceFxIn` `look.yzw`).
/// [`crate::InstanceFx::NONE`] is `[0, 0, 0]`, matching zero-initialized memory.
/// `scale`: the metres in a unit of its mesh at rest.
pub(crate) fn fx_bits(fx: &crate::InstanceFx, scale: f32) -> [u32; 3] {
    let pack_rgb = |c: Vec3| -> u32 {
        let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        (q(c.x) << 16) | (q(c.y) << 8) | q(c.z)
    };
    let flash_q = if fx.flash.is_finite() {
        (fx.flash.clamp(0.0, 1.0) * 255.0 + 0.5) as u32
    } else {
        0
    } & 0xFF;
    let flash_rgb = if flash_q > 0 {
        pack_rgb(fx.flash_color)
    } else {
        fx.lit & 0xFF_FFFF
    };
    let group = match fx.outline {
        0 => 0u32,
        g => 1 + g % 255,
    } & 0xFF;
    // Bits [16..24]: hidden steps (0..=255); bit [24]: fade_cross (bit 8 of hidden_bits).
    let hidden = fx.hidden_bits() & 0x1FF;
    // Bits [28..32]: the step of the noise it dissolves by.
    let grain = if fx.dissolving() {
        grain_step(fx.grain, scale)
    } else {
        0
    };
    let fx_packed =
        flash_q | (group << 8) | (hidden << 16) | (u32::from(fx.sightlines) << 25) | (grain << 28);
    let tint_rgb = pack_rgb(Vec3::ONE - fx.tint.clamp(Vec3::ZERO, Vec3::ONE));
    let [low, high] = fx.worn.to_le_bytes().map(u32::from);
    [fx_packed, flash_rgb | (low << 24), tint_rgb | (high << 24)]
}

/// The step of the noise whose cells are about `grain` metres on a mesh with
/// `scale` metres to its unit: 1 to 15, 2^(step - 8) cells a unit
/// (noise.wgsl `grain_noise`).
pub(crate) fn grain_step(grain: f32, scale: f32) -> u32 {
    let cells = scale / grain.max(1e-6);
    (cells.max(1e-6).log2().round() + 8.0).clamp(1.0, 15.0) as u32
}

/// The metres in a unit of what `m` places.
pub(crate) fn metres(m: &Mat4) -> f32 {
    m.x_axis.truncate().length()
}

/// Whether an instance with this [`GpuTransform::fx_packed`] casts
/// (instance.wgsl `look_casts`).
pub(crate) fn casts(fx_packed: u32) -> bool {
    let steps = (fx_packed >> 16) & 0x1FF;
    fx_packed >> 28 != 0 || (steps & 0xFF) <= 127 + (steps >> 8)
}

/// Packs [`GpuTransform::meta_bits`] (`InstanceFxIn` `look.x`):
/// - `[0..16]`: optional array-map layer plus one (`None` -> `0`, material default)
/// - `[16..24]`: foliage sway (`unorm8` mapped over `0.0..=SWAY_MAX`)
/// - `[24]`: `NO_RECEIVE_SHADOWS_BIT` when `!receive_shadows`
///
/// Material layer and foliage sway occupy independent bit ranges, eliminating
/// any mutual exclusion while keeping `[0u32; 4]` as the default identity.
pub(crate) fn meta_bits(material_layer: Option<u32>, sway: f32, receive_shadows: bool) -> u32 {
    let layer = material_layer.map_or(0u32, |l| l.min(65_534) + 1) & 0xFFFF;
    let sway_q = if sway.is_finite() {
        ((sway.clamp(0.0, SWAY_MAX) / SWAY_MAX) * 255.0 + 0.5) as u32
    } else {
        0
    } & 0xFF;
    let no_shadow = if receive_shadows {
        0
    } else {
        NO_RECEIVE_SHADOWS_BIT
    };
    layer | (sway_q << 16) | no_shadow
}

/// The sway [`meta_bits`] packed, as foliage_sway.wgsl `foliage_sway` reads it.
pub(crate) fn sway(meta_bits: u32) -> f32 {
    ((meta_bits >> 16) & 0xff) as f32 * (SWAY_MAX / 255.0)
}

/// The columns of `m` as the GPU reads them ([`GpuTransform::columns`]).
pub(crate) fn gpu_columns(m: &Mat4) -> [[f32; 3]; 4] {
    // Written out: an array map is a loop of closure calls in the dev profile.
    let (x, y, z, w) = (m.x_axis, m.y_axis, m.z_axis, m.w_axis);
    [
        [x.x, x.y, x.z],
        [y.x, y.y, y.z],
        [z.x, z.y, z.z],
        [w.x, w.y, w.z],
    ]
}

/// `m` as the GPU reads it, default layer/sway/shadows, no look ([`GpuTransform`]).
pub(crate) fn gpu_transform(m: &Mat4) -> GpuTransform {
    GpuTransform {
        columns: gpu_columns(m),
        meta_bits: 0,
        fx_packed: 0,
        flash_rgb: 0,
        tint_rgb: 0,
    }
}

/// One (mesh, material, caster) run of the sorted instances.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Run {
    pub mesh: usize,
    pub material: usize,
    /// Its instances cast shadows ([`Instance::cast_shadows`]): a run that
    /// does not is left out of the shadow passes.
    pub cast: bool,
    /// Its instances are fading in ([`crate::InstanceFx::reveal`] below
    /// 1): the run's fragments are cut by the dither in every pass, so it
    /// draws with the pipelines that keep the discard and off the cluster
    /// path (`batches.rs`). Whole instances never share a run with them.
    pub reveal: bool,
    /// What the weather left on its instances is their own
    /// ([`crate::InstanceFx::worn`]) and lies by the place on the instance:
    /// they draw with the full vertex stages, off the cluster path, the
    /// bindless and the lean ones and the baked light, and from no quantised
    /// vertices, whose places are not the mesh's.
    pub worn: bool,
    /// Its instances' three.js layer mask ([`RenderScene::instance_layers`]):
    /// a camera draws the run when the masks share a bit (`views.rs`).
    pub layers: u32,
    pub first: u32,
    pub count: u32,
    /// Allocated capacity in `SortedInstances::arena` (`count <= capacity`).
    pub capacity: u32,
    /// The run draws its mesh's compact vertices (`compact.rs`): this
    /// undoes their quantisation, as the right factor of each instance's
    /// GPU transform.
    pub dequant: Option<Mat4>,
    /// Its material samples texture arrays: its instances carry their
    /// layer ([`GpuTransform::layer`]).
    pub array: bool,
    /// Its instances mirror the mesh ([`mirrors`]): its triangles wind the
    /// other way as seen ([`crate::Faces::mirrored`]).
    pub mirrored: bool,
    /// Whether this run holds leading static instances (`i < static_count`).
    pub is_static: bool,
    /// The box of its instances' world spheres ([`fold_box`]). A pass under
    /// GPU culling draws a run whole, whatever the GPU keeps of it, so it
    /// leaves out the runs whose box misses it ([`crate::Batch::reaches`]).
    pub reach: Option<(Vec3, Vec3)>,
}

/// Whether `m` mirrors what it places: a negative determinant, which turns
/// every triangle's winding as seen (glTF: such a node's triangles are
/// wound the other way).
pub fn mirrors(m: &Mat4) -> bool {
    let (x, y, z) = (
        m.x_axis.truncate(),
        m.y_axis.truncate(),
        m.z_axis.truncate(),
    );
    x.dot(y.cross(z)) < 0.0
}

/// An instance's GPU transform in `run`.
fn run_transform(m: &Mat4, inst: &Instance, run: &Run) -> GpuTransform {
    let mut t = match run.dequant {
        Some(d) => gpu_transform(&(*m * d)),
        None => gpu_transform(m),
    };
    let [fx_packed, flash_rgb, tint_rgb] = run_look(inst, run);
    t.meta_bits = run_meta(inst, run);
    t.fx_packed = fx_packed;
    t.flash_rgb = flash_rgb;
    t.tint_rgb = tint_rgb;
    t
}

/// An instance's look ([`fx_bits`]) in `run`: whole where the run is, though
/// it is fading ([`SortedInstances::held`]).
fn run_look(inst: &Instance, run: &Run) -> [u32; 3] {
    let mut fx = inst.fx;
    if !run.reveal {
        (fx.reveal, fx.sightlines) = (1.0, 0);
    }
    fx_bits(&fx, metres(&inst.transform))
}

/// An instance's [`GpuTransform::meta_bits`] in `run`.
fn run_meta(inst: &Instance, run: &Run) -> u32 {
    let layer = if run.array { inst.material_layer } else { None };
    // What carries its own weather moves, and keeps its edges; the lit pass
    // puts its mud in these bits (pbr.wgsl `worn_vertex`).
    let edges = if inst.fx.worn == 0 {
        u32::from(inst.fx.seam.min(15)) | (u32::from(inst.fx.join.min(7)) << 4)
    } else {
        0
    };
    meta_bits(layer, inst.sway, inst.receive_shadows) | (edges << 25)
}

/// Per-axis change revisions for [`SortedInstances`]. Consumers key their
/// caches on only the axis they depend on instead of a single global counter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InstanceRevisions {
    /// Incremented on every [`SortedInstances::update`] call (required for
    /// frame-continuity checks such as shadow hash diffing and sway history).
    pub update: u64,
    /// Incremented whenever the sorted runs / instance slots rebuild.
    pub structure: u64,
    /// Incremented on rebuild or when any instance's transform changes.
    pub transform: u64,
    /// Incremented on rebuild or when any instance's look/fx/meta changes.
    pub look: u64,
    /// Incremented on rebuild or when any instance's sway changes.
    pub sway: u64,
    /// Incremented when the material alias table or material count changes.
    pub material_map: u64,
    /// Incremented on rebuild or when any run reach / sphere box changes.
    pub bounds: u64,
}

struct RefreshStats {
    moved: usize,
    look_changed: bool,
    sway_changed: bool,
    bounds_changed: bool,
}

/// The sorted instances of the last frame and what was derived from them.
/// Persistent bin identity: instances sharing a `BinKey` live contiguously in
/// one `Run` allocated from `SortedInstances::arena`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct BinKey {
    mesh: usize,
    material: usize,
    cast: bool,
    reveal: bool,
    worn: bool,
    layers: u32,
    mirrored: bool,
    is_static: bool,
}

fn run_key(r: &Run) -> BinKey {
    BinKey {
        mesh: r.mesh,
        material: r.material,
        cast: r.cast,
        reveal: r.reveal,
        worn: r.worn,
        layers: r.layers,
        mirrored: r.mirrored,
        is_static: r.is_static,
    }
}

#[derive(Default)]
pub(crate) struct SortedInstances {
    /// The scene they came from (a cache is per scene).
    scene: u64,
    /// Per submitted instance, its (mesh, material) indices, its caster
    /// and fading flags ([`run_flags`]) and layer mask.
    keys: Vec<(u32, u32, u8, u32)>,
    /// The instances not drawn as they ask, ascending, what they would draw
    /// with not being made yet: whole though they are fading, having been
    /// whole before, or left out ([`WITHHELD`]), having been in no picture.
    held: Vec<u32>,
    /// What those will draw with, once each ([`SortedInstances::awaited`]).
    awaited: Vec<Draws>,
    /// Whether some are left out ([`SortedInstances::withholds`]).
    withholds: bool,
    /// The models left out whole while a part of theirs is not made.
    models: Models,
    /// Per drawn mesh the runs were built with: its index, local bounds
    /// and whether it was empty (an empty mesh's instances are dropped).
    meshes: Vec<(usize, MeshInfo)>,
    runs: Vec<Run>,
    /// Coalescing free-list arena managing `[r.first .. r.first + r.capacity)`
    /// across `order`, `matrices`, `spheres`, `transforms`, `looks`.
    arena: crate::gpu::ranges::Ranges,
    /// Map from `BinKey` to index in `runs` (which stays sorted by `first`).
    bin_of_key: rustc_hash::FxHashMap<BinKey, usize>,
    /// Refcounts of hidden instances per `Ahead` key for O(1) incremental
    /// hide/unhide tracking.
    ahead_counts: rustc_hash::FxHashMap<Ahead, u32>,
    /// Per sorted instance: its submission index, its transform as last
    /// seen, its world sphere and its GPU transform. `spheres` and
    /// `transforms` are lent to the frame ([`SortedInstances::update`]) and
    /// given back by [`SortedInstances::restore`]; a frame that never gives
    /// them back leaves the next one to rebuild.
    order: Vec<u32>,
    matrices: Vec<Mat4>,
    spheres: Vec<(Vec3, f32)>,
    transforms: Vec<GpuTransform>,
    /// The spheres' box (min and max), `None` when there are none.
    sphere_box: Option<(Vec3, Vec3)>,
    /// The materials whose instances the last rebuild left out (wireframe
    /// materials, drawn by the lines pass).
    skipped: Vec<u32>,
    /// Per sorted instance, its own material's index and its sway (as
    /// bits) as last seen: with its GPU transform, what the static shadow
    /// cache hashes of it ([`Sorted::changed`]).
    looks: Vec<(u32, u32)>,
    /// The sorted instances whose GPU transform or look the last refresh
    /// found changed.
    changed: Vec<u32>,
    /// The submitted instances as the last sort or refresh read them, and
    /// each one's sorted slot (`u32::MAX`: not drawn): a refresh compares
    /// the submission with them in its own order and visits through the
    /// sort only the instances that differ.
    seen: Vec<Instance>,
    slots: Vec<u32>,
    /// What else the keys were read from: each material's batch material
    /// ([`drawn`]), the instances' layer masks, and the mesh and material
    /// counts the handles were checked against. While these and an
    /// instance hold, so does its key.
    keyed: (Vec<u32>, Vec<u32>, usize, usize),
    /// Moves on whenever a sorted instance's GPU transform may have
    /// changed ([`Sorted::content`]).
    content: u64,
    /// The producer's number of the list last read
    /// ([`crate::KeptInstances::list`]; 0: none).
    list: u64,
    /// Per-axis change revisions.
    revisions: InstanceRevisions,
    /// The materials whose shader parameters moved this frame, ascending
    /// ([`SortedInstances::set_params_moved`]).
    params_moved: Vec<u32>,
    /// What the still hidden instances the last rebuild left out will
    /// draw with, once each ([`SortedInstances::ahead`]).
    ahead: Vec<Ahead>,
    /// Reusable scratch for submission indices that differ from `seen`.
    differ_scratch: Vec<u32>,
    /// Reusable scratch for candidate indices when `refresh` scans unkeyed.
    candidates_scratch: Vec<u32>,
    /// Reusable bitset scratch for dirty sorted slots inside `refresh`.
    dirty_scratch: Vec<u64>,
    /// Cached `objects_moved` result and `previous_transforms.len()` for
    /// same-list repeat renders (e.g. `render_capture` warmup).
    last_objects_moved: bool,
    last_prev_len: usize,
    /// Last seen `scene.material_serial()` and whether `params_moved` was
    /// non-empty, to skip O(M) `drawn`/`skipped` checks on steady frames.
    last_material_serial: Option<u64>,
    had_params_moved: bool,
    /// Last seen `scene.objects.static_count`.
    last_static_count: usize,
}

/// The material `m`'s instances batch under: the one it is an alias of
/// ([`RenderScene::alias_material`]), unless either's shader parameters
/// moved this frame. Equal parameters now do not make equal previous ones
/// (`previous_shader_params()`, the prepass's motion), so each of the two
/// then draws with its own uniform, and they batch again from the next frame.
fn drawn(scene: &RenderScene, params_moved: &[u32], m: usize) -> usize {
    let o = scene.drawn_material(m);
    let moved = |i: usize| params_moved.binary_search(&(i as u32)).is_ok();
    if o != m && (moved(m) || moved(o)) {
        m
    } else {
        o
    }
}

/// What [`SortedInstances::update`] lends a frame.
pub(crate) struct Sorted {
    /// Per sorted instance (only those of non-empty meshes).
    pub transforms: Vec<GpuTransform>,
    pub spheres: Vec<(Vec3, f32)>,
    /// Per sorted instance, its index in the submission.
    pub submission: Vec<u32>,
    /// The box of `spheres` as [`fold_box`] folds it.
    pub sphere_box: Option<(Vec3, Vec3)>,
    /// Per-axis change revisions as of this update.
    pub revisions: InstanceRevisions,
    /// The sorted instances (indices into `transforms`) whose GPU
    /// transform, own material or sway changed since the update before;
    /// `None` when they were sorted afresh (any of them may have).
    pub changed: Option<Vec<u32>>,
    /// Every submitted instance is the update before's, bit for bit.
    pub still: bool,
    /// An instance's previous transform ([`crate::SceneObjects::previous_transforms`],
    /// when there is one per instance) is not its transform: read in the
    /// same pass as the comparison, for the frame's motion.
    pub objects_moved: bool,
    /// The sorted GPU transforms are those of every update with the same
    /// number here, bit for bit (a buffer they were written to holds them).
    pub content: u64,
}

/// What the sort needs of a mesh: its local bounds as (centre, half
/// extent) and whether it is empty (draws nothing).
pub(crate) type MeshInfo = (Option<(Vec3, Vec3)>, bool);

/// An instance's world bounding sphere: its mesh's local box through the
/// transform, the radius scaled by the transform's largest axis.
fn world_sphere(m: &Mat4, bounds: Option<(Vec3, Vec3)>) -> (Vec3, f32) {
    match bounds {
        Some((c, e)) => {
            let scale = m
                .x_axis
                .truncate()
                .length()
                .max(m.y_axis.truncate().length())
                .max(m.z_axis.truncate().length());
            (m.transform_point3(c), e.length() * scale)
        }
        None => (m.w_axis.truncate(), 0.0),
    }
}

/// Folds spheres into a box (min and max corner), starting from `start`.
pub(crate) fn fold_box(
    start: Option<(Vec3, Vec3)>,
    spheres: impl IntoIterator<Item = (Vec3, f32)>,
) -> Option<(Vec3, Vec3)> {
    let (mut lo, mut hi) = start.unwrap_or((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)));
    for (c, r) in spheres {
        lo = lo.min(c - Vec3::splat(r));
        hi = hi.max(c + Vec3::splat(r));
    }
    (lo.x <= hi.x).then_some((lo, hi))
}

fn sphere_touches_box(sphere: (Vec3, f32), lo: Vec3, hi: Vec3) -> bool {
    let (c, r) = sphere;
    if !c.is_finite() || !r.is_finite() || !lo.is_finite() || !hi.is_finite() {
        return true;
    }
    let s_lo = c - Vec3::splat(r);
    let s_hi = c + Vec3::splat(r);
    s_lo.x <= lo.x
        || s_lo.y <= lo.y
        || s_lo.z <= lo.z
        || s_hi.x >= hi.x
        || s_hi.y >= hi.y
        || s_hi.z >= hi.z
}

fn box_touches_box(inner: (Vec3, Vec3), outer: (Vec3, Vec3)) -> bool {
    let ((ilo, ihi), (olo, ohi)) = (inner, outer);
    if !ilo.is_finite() || !ihi.is_finite() || !olo.is_finite() || !ohi.is_finite() {
        return true;
    }
    ilo.x <= olo.x
        || ilo.y <= olo.y
        || ilo.z <= olo.z
        || ihi.x >= ohi.x
        || ihi.y >= ohi.y
        || ihi.z >= ohi.z
}

fn union_box(a: Option<(Vec3, Vec3)>, b: Option<(Vec3, Vec3)>) -> Option<(Vec3, Vec3)> {
    match (a, b) {
        (Some((alo, ahi)), Some((blo, bhi))) => Some((alo.min(blo), ahi.max(bhi))),
        (a, None) => a,
        (None, b) => b,
    }
}

fn same_box(a: Option<(Vec3, Vec3)>, b: Option<(Vec3, Vec3)>) -> bool {
    match (a, b) {
        (Some((alo, ahi)), Some((blo, bhi))) => {
            alo.to_array().map(f32::to_bits) == blo.to_array().map(f32::to_bits)
                && ahi.to_array().map(f32::to_bits) == bhi.to_array().map(f32::to_bits)
        }
        (None, None) => true,
        _ => false,
    }
}

/// Whether a run reaching `reach` ([`Run::reach`]; none: not known) may
/// touch the volume inside `planes` (`n · p + d >= 0` inside). False only
/// when its box lies outside one of them, where a GPU cull of that volume
/// keeps none of its instances: the box is widened past the rounding of
/// the GPU's own spheres (cull.wgsl), so a run is never found out of a
/// volume the GPU keeps one of its instances in.
pub(crate) fn reaches(reach: Option<(Vec3, Vec3)>, planes: &[glam::Vec4]) -> bool {
    let Some((lo, hi)) = reach else {
        return true;
    };
    let pad = 1e-4 * (lo.abs().max(hi.abs()).max_element() + (hi - lo).max_element());
    let (lo, hi) = (lo - Vec3::splat(pad), hi + Vec3::splat(pad));
    planes.iter().all(|p| {
        let n = p.truncate();
        n.dot(Vec3::select(n.cmpge(Vec3::ZERO), hi, lo)) + p.w >= 0.0
    })
}

/// A run's [`Run::dequant`]: none for one fading in (the compact shadow
/// pipeline has no fragment to cut) or carrying its own weather
/// ([`Run::worn`]), which draw their mesh's f32 vertices.
fn run_dequant(
    dequant: &impl Fn(usize, usize) -> Option<Mat4>,
    mesh: usize,
    material: usize,
    whole: bool,
) -> Option<Mat4> {
    if whole { None } else { dequant(mesh, material) }
}

/// Whether an instance is fading in ([`Run::reveal`]).
fn revealing(inst: &Instance) -> bool {
    inst.fx.hidden_steps() != 0 || inst.fx.sightlines != 0
}

/// Whether an instance fading in is still wholly hidden
/// ([`crate::InstanceFx::reveal`] 0): every pass would cut all of it, so
/// it is in no run, and the frame makes its pipelines ahead ([`Ahead`]).
fn hidden(inst: &Instance) -> bool {
    inst.fx.hidden_steps() >= 255
}

/// In an instance's flags: it draws in a fading run ([`Run::reveal`]).
const FADING: u8 = 1 << 1;
/// In an instance's flags: it is still hidden, or [`WITHHELD`].
const HIDDEN: u8 = 1 << 2;
/// In an instance's flags: in no run, though it asks to be drawn, for what
/// it draws with is not made. A pass each would leave it out until its own
/// pipeline is, and the shadow's is made first: a shadow of nothing.
const WITHHELD: u8 = 1 << 5;
/// In an instance's flags: it draws in a run of its own place ([`Run::worn`]).
const OWN_PLACE: u8 = 1 << 4;

/// What an instance's key holds of its flags: bit 0 that it casts
/// shadows, [`FADING`], [`HIDDEN`], bit 3 that it sits in the leading static
/// partition (`i < static_count`), [`OWN_PLACE`]. `held`: it is fading and
/// drawn whole ([`SortedInstances::held`]).
fn run_flags(inst: &Instance, is_static: bool, held: bool) -> u8 {
    let own = if held {
        inst.fx.worn != 0
    } else {
        inst.fx.own_place()
    };
    u8::from(inst.cast_shadows)
        | if revealing(inst) && !held { FADING } else { 0 }
        | if hidden(inst) { HIDDEN } else { 0 }
        | (u8::from(is_static) << 3)
        | if own { OWN_PLACE } else { 0 }
}

/// What an instance the camera sees draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Draws {
    pub what: Ahead,
    /// [`Run::reveal`] and [`Run::worn`].
    pub reveal: bool,
    pub worn: bool,
}

/// What a still hidden instance will draw with once its fade starts: the
/// frame starts the pipelines of its run, fading in and whole, without
/// waiting for them or drawing it (`Renderer::ahead_batches`), so the
/// frame that first shows it compiles nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Ahead {
    pub mesh: usize,
    pub material: usize,
    pub cast: bool,
    pub mirrored: bool,
}

/// An instance's own material and its sway (as bits): what the static
/// shadow cache hashes of it besides its GPU transform and mesh.
fn look(inst: &Instance) -> (u32, u32) {
    (inst.material.index() as u32, inst.sway.to_bits())
}

fn same_bits(a: &Mat4, b: &Mat4) -> bool {
    bytemuck::cast_ref::<Mat4, [u32; 16]>(a) == bytemuck::cast_ref::<Mat4, [u32; 16]>(b)
}

/// Numeric equality for motion, including signed zero and NaN as Mat4's
/// equality does. Reduce without an early-exit branch per matrix lane:
/// the still scene compares all sixteen lanes for every instance.
pub(crate) fn same_transform(a: &Mat4, b: &Mat4) -> bool {
    a.to_cols_array()
        .into_iter()
        .zip(b.to_cols_array())
        .fold(true, |same, (a, b)| same & (a == b))
}

/// Whether two instance looks are the same, bit for bit.
fn same_fx(a: &crate::InstanceFx, b: &crate::InstanceFx) -> bool {
    let fx = |f: &crate::InstanceFx| {
        [
            f.flash.to_bits(),
            f.flash_color.x.to_bits(),
            f.flash_color.y.to_bits(),
            f.flash_color.z.to_bits(),
            f.tint.x.to_bits(),
            f.tint.y.to_bits(),
            f.tint.z.to_bits(),
            f.outline,
            f.lit,
            f.reveal.to_bits(),
            f.grain.to_bits(),
            u32::from(f.sightlines)
                | (u32::from(f.fade_out) << 8)
                | (u32::from(f.worn) << 9)
                | (u32::from(f.seam) << 25)
                | (u32::from(f.join) << 29),
        ]
    };
    fx(a) == fx(b)
}

/// Whether two instances are the same, bit for bit: everything a sort or
/// a refresh reads of one (its transform, layer, look, flags and sway).
fn same_instance(a: &Instance, b: &Instance) -> bool {
    a.mesh == b.mesh
        && a.material == b.material
        && same_bits(&a.transform, &b.transform)
        && a.material_layer == b.material_layer
        && same_fx(&a.fx, &b.fx)
        && a.cast_shadows == b.cast_shadows
        && a.receive_shadows == b.receive_shadows
        && a.sway.to_bits() == b.sway.to_bits()
}

impl SortedInstances {
    /// The materials whose shader parameters moved this frame (ascending),
    /// before [`SortedInstances::update`]: none of them draws in another's
    /// batch, nor any of their aliases in theirs.
    pub fn set_params_moved(&mut self, materials: Vec<u32>) {
        self.params_moved = materials;
    }

    /// Which models are held for their skinned parts, before
    /// [`SortedInstances::update`] ([`Models::begin`]).
    pub fn begin_models(
        &mut self,
        scene: &RenderScene,
        idle: bool,
        made: impl Fn(&crate::SkinnedInstance) -> bool,
    ) {
        let same_scene = self.scene == scene.id();
        self.models.begin(&scene.objects, same_scene, idle, made);
    }

    /// Whether the skinned instance at `i` is left out with its model.
    pub fn leaves_out_skinned(&self, scene: &RenderScene, i: usize) -> bool {
        self.models.leaves_out(&scene.objects, i)
    }

    /// The frame's sorted instances, from the last frame's where they still
    /// hold. Fails on an instance whose mesh or material index is not below
    /// `meshes` / `materials` (the renderer's copies of the scene's);
    /// `mesh` describes the mesh at an index below `meshes`, `dequant` a
    /// (mesh, material) run's [`Run::dequant`], `array` whether a material
    /// samples texture arrays ([`Run::array`]), `skip` whether a material's
    /// instances are left out (a wireframe material, `lines.rs`), `made`
    /// whether what an instance draws with is: until it is, one that was
    /// whole when its fade began stays so, and one new to the picture is
    /// left out of every pass.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        scene: &RenderScene,
        meshes: usize,
        mesh: impl Fn(usize) -> MeshInfo,
        materials: usize,
        dequant: impl Fn(usize, usize) -> Option<Mat4>,
        array: impl Fn(usize) -> bool,
        skip: impl Fn(usize) -> bool,
        made: impl Fn(&Draws) -> bool,
    ) -> Result<Sorted, RenderError> {
        let instances = &scene.objects.instances;
        let n = instances.len();
        let old_n = self.seen.len();
        let prev_list = self.list;
        let prev_meshes = self.keyed.2;
        let static_count = scene.objects.static_count.min(n);
        self.revisions.update = self.revisions.update.wrapping_add(1);
        let same_scene = self.scene == scene.id();
        let mut same = same_scene && self.keys.len() == n;
        self.scene = scene.id();
        // What the keys are read from besides the instances (compare in place
        // against cached table and layers with zero per-frame allocations).
        let mat_serial = scene.material_serial();
        let materials_unchanged = same_scene
            && self.keyed.0.len() == materials
            && self.keyed.3 == materials
            && self.last_material_serial == Some(mat_serial)
            && self.params_moved.is_empty()
            && !self.had_params_moved;
        let mut table_same =
            materials_unchanged || (self.keyed.0.len() == materials && self.keyed.3 == materials);
        if table_same && !materials_unchanged {
            for m in 0..materials {
                if self.keyed.0[m] != drawn(scene, &self.params_moved, m) as u32 {
                    table_same = false;
                    break;
                }
            }
        }
        let layers = &scene.objects.instance_layers;
        let layers_same = self.keyed.1 == *layers;
        let kept = scene.objects.kept;
        let common_vouched = kept.count.min(old_n).min(n);
        let layers_prefix_same = layers_same
            || (self.keyed.1.is_empty() && layers.is_empty())
            || (0..common_vouched.min(self.keyed.1.len().max(layers.len()))).all(|i| {
                crate::views::layer_of(&self.keyed.1, i) == crate::views::layer_of(layers, i)
            });
        let static_same = self.last_static_count == static_count;
        let keyed = same
            && old_n == n
            && self.slots.len() == n
            && table_same
            && layers_same
            && static_same
            && prev_meshes == meshes;
        // Incremental tail add/remove when a producer vouches a common prefix.
        let tail_delta = !keyed
            && same_scene
            && old_n > 0
            && self.slots.len() == old_n
            && self.keys.len() == old_n
            && self.transforms.len() == self.order.len()
            && self.spheres.len() == self.order.len()
            && table_same
            && static_same
            && prev_meshes <= meshes
            && kept.from != 0
            && kept.from == prev_list
            && layers_prefix_same;
        // Same-length layer-only edit when everything else holds.
        let layer_delta = !keyed
            && !tail_delta
            && same_scene
            && old_n == n
            && old_n > 0
            && self.slots.len() == n
            && self.keys.len() == n
            && self.transforms.len() == self.order.len()
            && self.spheres.len() == self.order.len()
            && table_same
            && static_same
            && prev_meshes <= meshes
            && !layers_same;
        let mut differ = std::mem::take(&mut self.differ_scratch);
        differ.clear();
        if layer_delta {
            for i in 0..n {
                if crate::views::layer_of(&self.keyed.1, i) != crate::views::layer_of(layers, i)
                    || !same_instance(&self.seen[i], &instances[i])
                {
                    differ.push(i as u32);
                }
            }
        }
        if !table_same {
            self.keyed.0.clear();
            self.keyed
                .0
                .extend((0..materials).map(|m| drawn(scene, &self.params_moved, m) as u32));
            self.revisions.material_map = self.revisions.material_map.wrapping_add(1);
        }
        if !layers_same {
            self.keyed.1.clone_from(layers);
        }
        self.keyed.2 = meshes;
        self.keyed.3 = materials;
        self.last_material_serial = Some(mat_serial);
        self.had_params_moved = !self.params_moved.is_empty();
        self.last_static_count = static_count;
        // One pass in submission order: the instances that differ from
        // the update before's (only their keys and what derives from them
        // are read again), and whether one moved since its previous
        // transform.
        let same_frame = keyed && kept.list != 0 && kept.list == prev_list;
        let from_last = keyed && kept.from != 0 && kept.from == prev_list;
        let vouched = if same_frame {
            n
        } else if from_last {
            kept.count.min(n)
        } else if tail_delta {
            common_vouched
        } else {
            0
        };
        self.list = kept.list;
        let previous = &scene.objects.previous_transforms;
        let prev_len = previous.len();
        let previous = (prev_len == n).then_some(previous.as_slice());
        let mut objects_moved = false;
        if same_frame {
            if self.last_prev_len == prev_len {
                objects_moved = self.last_objects_moved;
            } else if let Some(p) = previous {
                objects_moved = p
                    .iter()
                    .zip(instances)
                    .any(|(p, i)| !same_transform(p, &i.transform));
            }
        } else if keyed || tail_delta {
            let common_n = old_n.min(n);
            if from_last || tail_delta {
                for &idx in &scene.objects.dirty_instances {
                    let i = idx as usize;
                    if i < vouched {
                        let b = &instances[i];
                        if !same_instance(&self.seen[i], b) {
                            differ.push(idx);
                        }
                        if !objects_moved && let Some(p) = previous {
                            objects_moved = !same_transform(&p[i], &b.transform);
                        }
                    }
                }
            }
            for (i, (a, b)) in self.seen[..common_n]
                .iter()
                .zip(&instances[..common_n])
                .enumerate()
                .skip(vouched)
            {
                if !same_instance(a, b) {
                    differ.push(i as u32);
                }
                if !objects_moved && let Some(p) = previous {
                    objects_moved = !same_transform(&p[i], &b.transform);
                }
            }
            if !objects_moved && let Some(p) = previous {
                for i in common_n..n {
                    if !same_transform(&p[i], &instances[i].transform) {
                        objects_moved = true;
                        break;
                    }
                }
            }
            // The promised instances' motion, unless promised too.
            let unpromised = if kept.still { 0 } else { vouched };
            if !objects_moved && let Some(p) = previous {
                let (p, i) = (&p[..unpromised], &instances[..unpromised]);
                objects_moved = p
                    .iter()
                    .zip(i)
                    .any(|(p, i)| !same_transform(p, &i.transform));
            }
        } else if let Some(p) = previous {
            objects_moved = p
                .iter()
                .zip(instances)
                .any(|(p, i)| !same_transform(p, &i.transform));
        }
        self.last_objects_moved = objects_moved;
        self.last_prev_len = prev_len;
        // The submission's keys against the last frame's (and kept for the
        // next), each checked against the scene's resources on the way.
        let known = if same_scene { self.keys.len() } else { 0 };
        self.keys.resize(n, (u32::MAX, u32::MAX, 1, 1));
        // One held whole changes its key when its pipelines are made, not
        // when it changes itself.
        if (keyed || tail_delta || layer_delta) && !self.held.is_empty() {
            let common = old_n.min(n) as u32;
            differ.extend(self.held.iter().filter(|&&i| i < common));
            og_core::sort::sort(&mut differ);
            differ.dedup();
        }
        self.held.clear();
        self.awaited.clear();
        self.withholds = false;
        let names = &scene.objects.instance_keys;
        let names = if names.len() == n { &names[..] } else { &[] };
        let mut late_models = rustc_hash::FxHashMap::<u64, u32>::default();
        let key_result = {
            let (keys, table) = (&mut self.keys, &self.keyed.0);
            let (held, awaited) = (&mut self.held, &mut self.awaited);
            let withholds = &mut self.withholds;
            let draws_of = |inst: &Instance, reveal, worn| Draws {
                what: Ahead {
                    mesh: inst.mesh.index(),
                    material: table[inst.material.index()] as usize,
                    cast: inst.cast_shadows,
                    mirrored: mirrors(&inst.transform),
                },
                reveal,
                worn,
            };
            // Whether the model instance `i` is of is new to the picture and
            // has a part that is not made. Its instances stand together: they
            // are walked once.
            let models = &self.models;
            let drawn_models = std::cell::OnceCell::new();
            let mut walked = (0..0, false);
            let mut model_waits = |i: usize, waits: &mut dyn FnMut(Draws) -> bool| {
                let Some(&(model, _)) = names.get(i) else {
                    return false;
                };
                if !walked.0.contains(&i) {
                    let same = |k: &usize| names[*k].0 == model;
                    let first = (0..i).rev().take_while(same).last().unwrap_or(i);
                    let end = (i..n).take_while(same).last().unwrap_or(i) + 1;
                    let late = models.late(model, || {
                        let part = (first..end).find(|&k| {
                            let inst = &instances[k];
                            !unseen(&inst.fx)
                                && inst.mesh.index() < meshes
                                && inst.material.index() < materials
                                && waits(draws_of(inst, revealing(inst), inst.fx.own_place()))
                        });
                        part.map(|k| names[k].1)
                    });
                    let late = late
                        .filter(|_| !drawn_models.get_or_init(|| models.drawn()).contains(&model));
                    late_models.extend(late.map(|part| (model, part)));
                    walked = (first..end, late.is_some());
                }
                walked.1
            };
            // Each asked for once: a town's instances share a few hundred.
            let mut asked = rustc_hash::FxHashMap::<Draws, bool>::default();
            let mut waits = |draws: Draws| {
                !*asked.entry(draws).or_insert_with(|| {
                    let ready = made(&draws);
                    if !ready {
                        awaited.push(draws);
                    }
                    ready
                })
            };
            let mut check_one = |i: usize| -> Result<(), RenderError> {
                let (key, inst) = (&mut keys[i], &instances[i]);
                let k = (inst.mesh.index(), inst.material.index());
                if k.0 >= meshes || k.1 >= materials {
                    return Err(RenderError::InvalidHandle(if k.0 >= meshes {
                        format!("instance {i}: mesh {}", k.0)
                    } else {
                        format!("instance {i}: material {}", k.1)
                    }));
                }
                // A material batches under the one it is an alias of
                // (RenderScene::alias_material): its instances join that run.
                let shown = i < known && key.2 & HIDDEN == 0;
                let other = (key.0, key.1) != (k.0 as u32, table[k.1]);
                let whole = shown && (other || key.2 & FADING == 0);
                let seen = !unseen(&inst.fx);
                let fading = revealing(inst);
                let hold =
                    whole && seen && fading && waits(draws_of(inst, true, inst.fx.own_place()));
                let mut flags = run_flags(inst, i < static_count, hold);
                let own = seen
                    && (!shown || other)
                    && waits(draws_of(inst, flags & FADING != 0, flags & OWN_PLACE != 0));
                let new = |k: &(u64, u32)| !models.drew(i, k.0);
                // Asked whatever its own answer: its model's skinned parts wait too.
                let whole_waits =
                    seen && names.get(i).is_some_and(new) && model_waits(i, &mut waits);
                let withheld = own || whole_waits;
                if withheld {
                    flags |= HIDDEN | WITHHELD;
                    *withholds = true;
                }
                if hold || withheld {
                    held.push(i as u32);
                }
                let k = (
                    k.0 as u32,
                    table[k.1],
                    flags,
                    crate::views::layer_of(layers, i),
                );
                if *key != k {
                    *key = k;
                    same = false;
                }
                Ok(())
            };
            if keyed || layer_delta {
                differ.iter().try_for_each(|&i| check_one(i as usize))
            } else if tail_delta {
                differ
                    .iter()
                    .try_for_each(|&i| check_one(i as usize))
                    .and_then(|()| (old_n.min(n)..n).try_for_each(&mut check_one))
            } else {
                (0..n).try_for_each(&mut check_one)
            }
        };
        if let Err(err) = key_result {
            // Never kept: the next frame compares afresh.
            self.keys.clear();
            self.differ_scratch = differ;
            return Err(err);
        }
        let (some, rest) = match (keyed || layer_delta, tail_delta) {
            (true, _) => (&differ[..], n..n),
            (false, true) => (&differ[..], old_n.min(n)..n),
            (false, false) => (&[][..], 0..n),
        };
        let visited = some.iter().map(|&i| i as usize).chain(rest);
        let drawn = |i: usize| {
            let name = names.get(i).filter(|_| self.keys[i].2 & HIDDEN == 0);
            name.map(|k| k.0)
        };
        self.models.note(n, visited, drawn);
        self.models.hold(&scene.objects, late_models);
        let same_dequant = |a: Option<Mat4>, b: Option<Mat4>| match (a, b) {
            (Some(a), Some(b)) => same_bits(&a, &b),
            (a, b) => a.is_none() && b.is_none(),
        };
        let invariants_ok = self.meshes.iter().all(|&(m, info)| mesh(m) == info)
            && self.runs.iter().all(|r| {
                same_dequant(
                    r.dequant,
                    run_dequant(&dequant, r.mesh, r.material, r.reveal || r.worn),
                ) && r.array == array(r.material)
            })
            && self.transforms.len() == self.order.len()
            && self.spheres.len() == self.order.len();
        same = same && invariants_ok;
        // The materials left out are the same ones (compare without fresh Vec alloc).
        let mut skipped_same = true;
        if !materials_unchanged {
            let mut skipped_idx = 0usize;
            for m in 0..materials as u32 {
                if skip(m as usize) {
                    if self.skipped.get(skipped_idx) != Some(&m) {
                        skipped_same = false;
                        break;
                    }
                    skipped_idx += 1;
                }
            }
            skipped_same &= skipped_idx == self.skipped.len();
            if !skipped_same {
                self.skipped.clear();
                for m in 0..materials as u32 {
                    if skip(m as usize) {
                        self.skipped.push(m);
                    }
                }
            }
        }
        same = same && skipped_same;
        same = same && old_n == n && self.slots.len() == n;
        let still = same && keyed && differ.is_empty();
        // Fast path: unchanged keys -> in-place refresh.
        let refreshed = if same {
            self.refresh(scene, &mesh, keyed.then_some(differ.as_slice()))
        } else {
            None
        };
        // Incremental binned path: handles key changes (cast/reveal/hidden/
        // layer/mirror/mesh/material) and tail adds/removes in O(touched)
        // without rebuilding untouched static bins.
        let mut patched = false;
        if refreshed.is_none() {
            let touched = differ.len() + old_n.abs_diff(n);
            let can_patch = (keyed || tail_delta || layer_delta)
                && old_n > 0
                && invariants_ok
                && skipped_same
                && touched > 0
                && touched * 4 <= n.max(16);
            if can_patch {
                patched =
                    self.patch_bins(scene, old_n, static_count, &differ, &mesh, &dequant, &array);
            }
        }
        self.differ_scratch = differ;
        let rebuilt = refreshed.is_none() && !patched;
        if let Some(stats) = refreshed {
            if stats.moved > 0 {
                self.revisions.transform = self.revisions.transform.wrapping_add(1);
            }
            if stats.look_changed {
                self.revisions.look = self.revisions.look.wrapping_add(1);
            }
            if stats.sway_changed {
                self.revisions.sway = self.revisions.sway.wrapping_add(1);
            }
            if stats.bounds_changed {
                self.revisions.bounds = self.revisions.bounds.wrapping_add(1);
            }
        } else if !patched {
            self.rebuild(scene, &mesh, &dequant, &array);
            self.revisions.structure = self.revisions.structure.wrapping_add(1);
            self.revisions.transform = self.revisions.transform.wrapping_add(1);
            self.revisions.look = self.revisions.look.wrapping_add(1);
            self.revisions.sway = self.revisions.sway.wrapping_add(1);
            self.revisions.bounds = self.revisions.bounds.wrapping_add(1);
        }
        if rebuilt || !self.changed.is_empty() || patched {
            self.content = self.content.wrapping_add(1);
        }
        Ok(Sorted {
            transforms: std::mem::take(&mut self.transforms),
            spheres: std::mem::take(&mut self.spheres),
            submission: std::mem::take(&mut self.order),
            sphere_box: self.sphere_box,
            revisions: self.revisions,
            changed: (!rebuilt).then(|| std::mem::take(&mut self.changed)),
            still,
            objects_moved,
            content: self.content,
        })
    }

    /// Per-axis change revisions as of the last [`SortedInstances::update`].
    pub fn revisions(&self) -> InstanceRevisions {
        self.revisions
    }

    /// The sorted runs from the last [`SortedInstances::update`].
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }

    /// The submission index at sorted slot `k` (after [`Self::restore`]),
    /// or `None` if out of bounds or a free slack slot.
    pub fn submission_of(&self, k: usize) -> Option<u32> {
        self.order.get(k).copied().filter(|&i| i != u32::MAX)
    }

    /// The transforms of the `count` sorted instances from `first`.
    pub fn transforms_of(&self, first: u32, count: u32) -> &[Mat4] {
        &self.matrices[first as usize..(first + count) as usize]
    }

    /// What the instances not drawn as they ask will draw with, not made yet.
    pub fn awaited(&self) -> &[Draws] {
        &self.awaited
    }

    /// Whether an instance that asks to be drawn is left out until what it
    /// draws with is made.
    pub fn withholds(&self) -> bool {
        self.withholds
    }

    /// Hidden instances whose pipelines are warmed ahead.
    pub fn ahead(&self) -> &[Ahead] {
        &self.ahead
    }

    /// Gives back what [`SortedInstances::update`] lent: `transforms` cut to
    /// the sorted instances (a frame appends culled copies after them).
    pub fn restore(
        &mut self,
        mut transforms: Vec<GpuTransform>,
        spheres: Vec<(Vec3, f32)>,
        submission: Vec<u32>,
    ) {
        transforms.truncate(submission.len());
        self.order = submission;
        self.transforms = transforms;
        self.spheres = spheres;
    }

    /// What the last update made of each submitted instance it left out
    /// (`seen` per submission; the sorted ones are their culls'): a
    /// wireframe material's (the lines pass draws it), one fading in that
    /// shows nothing yet, else one with nothing to draw.
    pub(crate) fn record_left_out(&self, scene: &RenderScene, seen: &mut [crate::Culled]) {
        let instances = scene.objects.instances.iter().zip(&self.keys);
        for ((&slot, (inst, key)), seen) in self.slots.iter().zip(instances).zip(seen) {
            if slot != u32::MAX {
                continue;
            }
            let material = drawn(scene, &self.params_moved, inst.material.index()) as u32;
            *seen = if self.skipped.binary_search(&material).is_ok() {
                crate::Culled::Lines
            } else if key.2 & HIDDEN != 0 {
                crate::Culled::FadingIn
            } else {
                crate::Culled::Empty
            };
        }
    }

    /// Sorts and derives everything again; returns how many instances it
    /// computed (all those drawn).
    fn rebuild(
        &mut self,
        scene: &RenderScene,
        mesh_info: &impl Fn(usize) -> MeshInfo,
        dequant: &impl Fn(usize, usize) -> Option<Mat4>,
        array: &impl Fn(usize) -> bool,
    ) -> usize {
        let instances = &scene.objects.instances;
        let static_count = scene.objects.static_count.min(instances.len());
        // The keys already resolve material aliases and layers. Read the
        // transform once per instance, not twice per sort comparison.
        let mut order: Vec<_> = instances
            .iter()
            .enumerate()
            .map(|(i, inst)| (i, mirrors(&inst.transform)))
            .collect();
        // Stable: instances of one batch keep their submission order. A
        // (mesh, material) pair's casters come first, then each layer mask
        // a run of its own (a camera draws or skips a run whole).
        og_core::sort::sort_by_key(&mut order, |&(i, mirrored)| {
            let (mesh, material, flags, layers) = self.keys[i];
            (
                mesh,
                material,
                flags & 1 == 0,
                (flags & FADING, flags & OWN_PLACE),
                layers,
                mirrored,
                i >= static_count,
            )
        });
        self.order.clear();
        self.matrices.clear();
        self.spheres.clear();
        self.transforms.clear();
        self.looks.clear();
        self.runs.clear();
        self.bin_of_key.clear();
        self.ahead_counts.clear();
        self.ahead.clear();
        self.meshes.clear();
        self.seen.clear();
        self.seen.extend_from_slice(instances);
        self.slots.clear();
        self.slots.resize(instances.len(), u32::MAX);
        for (i, mirrored) in order {
            let inst = &instances[i];
            let (mesh, material, flags, mask) = self.keys[i];
            let (mesh, material) = (mesh as usize, material as usize);
            let (cast, is_static) = (inst.cast_shadows, i < static_count);
            let (reveal, worn) = (flags & FADING != 0, flags & OWN_PLACE != 0);
            let (bounds, empty) = mesh_info(mesh);
            // Sorted by mesh: a mesh's instances are together.
            if self.meshes.last().is_none_or(|&(m, _)| m != mesh) {
                self.meshes.push((mesh, (bounds, empty)));
            }
            if empty || self.skipped.binary_search(&(material as u32)).is_ok() {
                continue;
            }
            if hidden(inst) {
                let ahead = Ahead {
                    mesh,
                    material,
                    cast,
                    mirrored,
                };
                let count = self.ahead_counts.entry(ahead).or_insert(0);
                if *count == 0 {
                    self.ahead.push(ahead);
                }
                *count += 1;
                continue;
            }
            if flags & WITHHELD != 0 {
                continue;
            }
            match self.runs.last_mut() {
                Some(r)
                    if r.mesh == mesh
                        && r.material == material
                        && r.cast == cast
                        && r.reveal == reveal
                        && r.worn == worn
                        && r.layers == mask
                        && r.mirrored == mirrored
                        && r.is_static == is_static =>
                {
                    r.count += 1;
                    r.capacity += 1;
                }
                _ => {
                    let idx = self.runs.len();
                    let run = Run {
                        mesh,
                        material,
                        cast,
                        reveal,
                        worn,
                        layers: mask,
                        first: self.order.len() as u32,
                        count: 1,
                        capacity: 1,
                        dequant: run_dequant(dequant, mesh, material, reveal || worn),
                        array: array(material),
                        mirrored,
                        is_static,
                        reach: None,
                    };
                    self.bin_of_key.insert(run_key(&run), idx);
                    self.runs.push(run);
                }
            }
            let m = inst.transform;
            let sphere = world_sphere(&m, bounds);
            self.spheres.push(sphere);
            let run = self.runs.last_mut().expect("pushed above");
            run.reach = fold_box(run.reach, [sphere]);
            self.transforms.push(run_transform(&m, inst, run));
            self.matrices.push(m);
            self.looks.push(look(inst));
            self.slots[i] = self.order.len() as u32;
            self.order.push(i as u32);
        }
        self.arena = crate::gpu::ranges::Ranges::default();
        if !self.order.is_empty() {
            let _ = self.arena.alloc(self.order.len() as u64);
        }
        self.sphere_box = fold_box(None, self.spheres.iter().copied());
        self.order.len()
    }

    /// Ensures mesh `m` is recorded in `self.meshes` (kept sorted by mesh index).
    fn record_mesh_info(&mut self, m: usize, info: MeshInfo) {
        if let Err(pos) = self.meshes.binary_search_by_key(&m, |&(id, _)| id) {
            self.meshes.insert(pos, (m, info));
        }
    }

    /// Removes submission index `sub_i` from its current bin via swap-remove
    /// (freeing the bin's arena range when empty).
    fn remove_slot(
        &mut self,
        sub_i: usize,
        dirty_reach: &mut Vec<BinKey>,
        box_may_shrink: &mut bool,
    ) {
        let k = self.slots[sub_i];
        if k == u32::MAX {
            return;
        }
        let run_idx = self.runs.partition_point(|r| r.first <= k) - 1;
        let key = run_key(&self.runs[run_idx]);
        let old_sphere = self.spheres[k as usize];
        let last = self.runs[run_idx].first + self.runs[run_idx].count - 1;
        if k != last {
            let moved_sub = self.order[last as usize];
            self.order[k as usize] = moved_sub;
            self.spheres[k as usize] = self.spheres[last as usize];
            self.transforms[k as usize] = self.transforms[last as usize];
            self.matrices[k as usize] = self.matrices[last as usize];
            self.looks[k as usize] = self.looks[last as usize];
            self.slots[moved_sub as usize] = k;
            self.changed.push(k);
        }
        self.order[last as usize] = u32::MAX;
        self.transforms[last as usize] = GpuTransform::default();
        self.spheres[last as usize] = (Vec3::ZERO, 0.0);
        self.slots[sub_i] = u32::MAX;
        self.runs[run_idx].count -= 1;
        let initial_reach = self.runs[run_idx].reach;
        let touched_reach =
            initial_reach.is_some_and(|(lo, hi)| sphere_touches_box(old_sphere, lo, hi));
        if touched_reach
            && let (Some(ir), Some(ib)) = (initial_reach, self.sphere_box)
            && box_touches_box(ir, ib)
        {
            *box_may_shrink = true;
        }
        if self.runs[run_idx].count == 0 {
            let removed = self.runs.remove(run_idx);
            self.arena
                .release(removed.first as u64, removed.capacity as u64);
            self.bin_of_key.remove(&key);
            for idx in run_idx..self.runs.len() {
                self.bin_of_key.insert(run_key(&self.runs[idx]), idx);
            }
            if let (Some(ir), Some(ib)) = (removed.reach, self.sphere_box)
                && box_touches_box(ir, ib)
            {
                *box_may_shrink = true;
            }
        } else if touched_reach && !dirty_reach.contains(&key) {
            dirty_reach.push(key);
        }
    }

    /// Inserts submission index `sub_i` into bin `key`, allocating or growing
    /// that bin in `self.arena` without disturbing any other bin. Returns
    /// `false` if the arena overflows `u32::MAX` (triggering a clean rebuild).
    #[allow(clippy::too_many_arguments)]
    fn insert_slot(
        &mut self,
        sub_i: usize,
        inst: &Instance,
        key: BinKey,
        bounds: Option<(Vec3, Vec3)>,
        dequant: &impl Fn(usize, usize) -> Option<Mat4>,
        array: &impl Fn(usize) -> bool,
    ) -> bool {
        let m = inst.transform;
        let sphere = world_sphere(&m, bounds);
        if let Some(&run_idx) = self.bin_of_key.get(&key)
            && self.runs[run_idx].count < self.runs[run_idx].capacity
        {
            let run = &mut self.runs[run_idx];
            let k = run.first + run.count;
            run.count += 1;
            run.reach = fold_box(run.reach, [sphere]);
            let gpu_t = run_transform(&m, inst, run);
            self.order[k as usize] = sub_i as u32;
            self.spheres[k as usize] = sphere;
            self.transforms[k as usize] = gpu_t;
            self.matrices[k as usize] = m;
            self.looks[k as usize] = look(inst);
            self.slots[sub_i] = k;
            self.changed.push(k);
            self.sphere_box = fold_box(self.sphere_box, [sphere]);
            return true;
        }
        let existing = self.bin_of_key.get(&key).copied();
        let old_count = existing.map_or(0, |idx| self.runs[idx].count);
        let new_cap = (old_count as u64 + 1).max(4).next_power_of_two();
        let Some((new_first_u64, actual_cap_u64)) =
            self.arena.try_alloc_aligned(new_cap, 1, 1, u32::MAX as u64)
        else {
            return false;
        };
        let (new_first, actual_cap) = (new_first_u64 as u32, actual_cap_u64 as u32);
        let needed = self.arena.end as usize;
        if self.order.len() < needed {
            self.order.resize(needed, u32::MAX);
            self.spheres.resize(needed, (Vec3::ZERO, 0.0));
            self.transforms.resize(needed, GpuTransform::default());
            self.matrices.resize(needed, Mat4::IDENTITY);
            self.looks.resize(needed, (0, 0));
        }
        let (run, refresh_from) = if let Some(old_idx) = existing {
            let mut run = self.runs.remove(old_idx);
            let old_first = run.first;
            let old_cap = run.capacity;
            for off in 0..old_count {
                let src = (old_first + off) as usize;
                let dst = (new_first + off) as usize;
                let moved_sub = self.order[src];
                self.order[dst] = moved_sub;
                self.spheres[dst] = self.spheres[src];
                self.transforms[dst] = self.transforms[src];
                self.matrices[dst] = self.matrices[src];
                self.looks[dst] = self.looks[src];
                self.slots[moved_sub as usize] = dst as u32;
                self.changed.push(dst as u32);
                self.order[src] = u32::MAX;
                self.transforms[src] = GpuTransform::default();
                self.spheres[src] = (Vec3::ZERO, 0.0);
            }
            self.arena.release(old_first as u64, old_cap as u64);
            run.first = new_first;
            run.count = old_count + 1;
            run.capacity = actual_cap;
            run.reach = fold_box(run.reach, [sphere]);
            (run, old_idx)
        } else {
            let run = Run {
                mesh: key.mesh,
                material: key.material,
                cast: key.cast,
                reveal: key.reveal,
                worn: key.worn,
                layers: key.layers,
                first: new_first,
                count: 1,
                capacity: actual_cap,
                dequant: run_dequant(dequant, key.mesh, key.material, key.reveal || key.worn),
                array: array(key.material),
                mirrored: key.mirrored,
                is_static: key.is_static,
                reach: fold_box(None, [sphere]),
            };
            (run, self.runs.len())
        };
        let k = new_first + old_count;
        let gpu_t = run_transform(&m, inst, &run);
        self.order[k as usize] = sub_i as u32;
        self.spheres[k as usize] = sphere;
        self.transforms[k as usize] = gpu_t;
        self.matrices[k as usize] = m;
        self.looks[k as usize] = look(inst);
        self.slots[sub_i] = k;
        self.changed.push(k);
        self.sphere_box = fold_box(self.sphere_box, [sphere]);
        let pos = self.runs.partition_point(|r| r.first < new_first);
        self.runs.insert(pos, run);
        for idx in refresh_from.min(pos)..self.runs.len() {
            self.bin_of_key.insert(run_key(&self.runs[idx]), idx);
        }
        true
    }

    /// Incrementally applies sparse instance key changes, mirror flips, and
    /// tail additions/removals directly on the persistent bin arena. Returns
    /// `false` if compaction or overflow requires a full `rebuild()`.
    #[allow(clippy::too_many_arguments)]
    fn patch_bins(
        &mut self,
        scene: &RenderScene,
        old_n: usize,
        static_count: usize,
        differ: &[u32],
        mesh_info: &impl Fn(usize) -> MeshInfo,
        dequant: &impl Fn(usize, usize) -> Option<Mat4>,
        array: &impl Fn(usize) -> bool,
    ) -> bool {
        let instances = &scene.objects.instances;
        let n = instances.len();
        let layers = &scene.objects.instance_layers;
        let mut dirty_reach: Vec<BinKey> = Vec::new();
        let mut box_may_shrink = false;
        let mut ahead_dirty = false;
        let mut any_moved = false;
        let mut any_look = false;
        let mut any_sway = false;
        let mut any_bounds = false;
        self.changed.clear();

        let ahead_of = |skipped: &[u32], inst: &Instance, mat: usize| -> Option<Ahead> {
            let mesh = inst.mesh.index();
            let (_, empty) = mesh_info(mesh);
            if empty || skipped.binary_search(&(mat as u32)).is_ok() || !hidden(inst) {
                return None;
            }
            Some(Ahead {
                mesh,
                material: mat,
                cast: inst.cast_shadows,
                mirrored: mirrors(&inst.transform),
            })
        };

        // 1. Tail removals (`n..old_n`).
        if n < old_n {
            for i in (n..old_n).rev() {
                let prev = self.seen[i];
                let prev_mat = self.keyed.0[prev.material.index()] as usize;
                if let Some(a) = ahead_of(&self.skipped, &prev, prev_mat)
                    && let Some(c) = self.ahead_counts.get_mut(&a)
                {
                    *c = c.saturating_sub(1);
                    if *c == 0 {
                        self.ahead_counts.remove(&a);
                        ahead_dirty = true;
                    }
                }
                if self.slots[i] != u32::MAX {
                    self.remove_slot(i, &mut dirty_reach, &mut box_may_shrink);
                    any_moved = true;
                    any_bounds = true;
                }
            }
            self.seen.truncate(n);
            self.slots.truncate(n);
            any_look = true;
            any_sway = true;
        }

        // 2. In-place edits (`differ` strictly below `old_n.min(n)`).
        let common = old_n.min(n);
        for &idx in differ {
            let i = idx as usize;
            if i >= common {
                continue;
            }
            let prev = self.seen[i];
            let inst = &instances[i];
            let prev_mat = self.keyed.0[prev.material.index()] as usize;
            let new_mat = self.keyed.0[inst.material.index()] as usize;
            let old_a = ahead_of(&self.skipped, &prev, prev_mat);
            let new_a = ahead_of(&self.skipped, inst, new_mat);
            if old_a != new_a {
                if let Some(a) = old_a
                    && let Some(c) = self.ahead_counts.get_mut(&a)
                {
                    *c = c.saturating_sub(1);
                    if *c == 0 {
                        self.ahead_counts.remove(&a);
                        ahead_dirty = true;
                    }
                }
                if let Some(a) = new_a {
                    let c = self.ahead_counts.entry(a).or_insert(0);
                    if *c == 0 {
                        ahead_dirty = true;
                    }
                    *c += 1;
                }
            }
            if prev.sway.to_bits() != inst.sway.to_bits() {
                any_sway = true;
            }
            if !same_fx(&prev.fx, &inst.fx)
                || prev.material != inst.material
                || prev.material_layer != inst.material_layer
                || prev.receive_shadows != inst.receive_shadows
            {
                any_look = true;
            }
            let mesh = inst.mesh.index();
            let (bounds, empty) = mesh_info(mesh);
            self.record_mesh_info(mesh, (bounds, empty));
            let drawable = !empty
                && self.skipped.binary_search(&(new_mat as u32)).is_err()
                && self.keys[i].2 & HIDDEN == 0;
            let new_key = BinKey {
                mesh,
                material: new_mat,
                cast: inst.cast_shadows,
                reveal: self.keys[i].2 & FADING != 0,
                worn: self.keys[i].2 & OWN_PLACE != 0,
                layers: crate::views::layer_of(layers, i),
                mirrored: mirrors(&inst.transform),
                is_static: i < static_count,
            };
            let cur_k = self.slots[i];
            let same_bin = cur_k != u32::MAX
                && drawable
                && self.bin_of_key.get(&new_key).is_some_and(|&r_idx| {
                    let r = &self.runs[r_idx];
                    cur_k >= r.first && cur_k < r.first + r.count
                });
            if same_bin {
                let k = cur_k as usize;
                let run_idx = self.bin_of_key[&new_key];
                let fx = run_look(inst, &self.runs[run_idx]);
                let meta = run_meta(inst, &self.runs[run_idx]);
                let seen_look = look(inst);
                if !same_bits(&inst.transform, &self.matrices[k]) {
                    let old_sphere = self.spheres[k];
                    let new_sphere = world_sphere(&inst.transform, bounds);
                    if let Some((lo, hi)) = self.runs[run_idx].reach
                        && sphere_touches_box(old_sphere, lo, hi)
                    {
                        if !dirty_reach.contains(&new_key) {
                            dirty_reach.push(new_key);
                        }
                        if let Some(ib) = self.sphere_box
                            && box_touches_box((lo, hi), ib)
                        {
                            box_may_shrink = true;
                        }
                    }
                    self.spheres[k] = new_sphere;
                    self.runs[run_idx].reach = fold_box(self.runs[run_idx].reach, [new_sphere]);
                    self.sphere_box = fold_box(self.sphere_box, [new_sphere]);
                    self.transforms[k] = GpuTransform {
                        columns: match self.runs[run_idx].dequant {
                            Some(d) => gpu_columns(&(inst.transform * d)),
                            None => gpu_columns(&inst.transform),
                        },
                        meta_bits: meta,
                        fx_packed: fx[0],
                        flash_rgb: fx[1],
                        tint_rgb: fx[2],
                    };
                    self.matrices[k] = inst.transform;
                    self.looks[k] = seen_look;
                    self.changed.push(cur_k);
                    any_moved = true;
                    any_bounds = true;
                } else {
                    let t = &mut self.transforms[k];
                    if meta != t.meta_bits
                        || fx != [t.fx_packed, t.flash_rgb, t.tint_rgb]
                        || seen_look != self.looks[k]
                    {
                        self.looks[k] = seen_look;
                        self.changed.push(cur_k);
                    }
                    t.meta_bits = meta;
                    t.fx_packed = fx[0];
                    t.flash_rgb = fx[1];
                    t.tint_rgb = fx[2];
                }
            } else {
                if cur_k != u32::MAX {
                    self.remove_slot(i, &mut dirty_reach, &mut box_may_shrink);
                    any_moved = true;
                    any_look = true;
                    any_bounds = true;
                }
                if drawable {
                    if !self.insert_slot(i, inst, new_key, bounds, dequant, array) {
                        return false;
                    }
                    any_moved = true;
                    any_bounds = true;
                }
            }
            self.seen[i] = *inst;
        }

        // 3. Tail additions (`old_n..n`).
        if n > old_n {
            self.seen.reserve(n - old_n);
            self.slots.reserve(n - old_n);
            for (i, inst) in instances.iter().enumerate().skip(old_n) {
                self.seen.push(*inst);
                self.slots.push(u32::MAX);
                let mesh = inst.mesh.index();
                let new_mat = self.keyed.0[inst.material.index()] as usize;
                let (bounds, empty) = mesh_info(mesh);
                self.record_mesh_info(mesh, (bounds, empty));
                if empty || self.skipped.binary_search(&(new_mat as u32)).is_ok() {
                    continue;
                }
                if hidden(inst) {
                    let a = Ahead {
                        mesh,
                        material: new_mat,
                        cast: inst.cast_shadows,
                        mirrored: mirrors(&inst.transform),
                    };
                    let c = self.ahead_counts.entry(a).or_insert(0);
                    if *c == 0 {
                        ahead_dirty = true;
                    }
                    *c += 1;
                    continue;
                }
                if self.keys[i].2 & WITHHELD != 0 {
                    continue;
                }
                let new_key = BinKey {
                    mesh,
                    material: new_mat,
                    cast: inst.cast_shadows,
                    reveal: self.keys[i].2 & FADING != 0,
                    worn: self.keys[i].2 & OWN_PLACE != 0,
                    layers: crate::views::layer_of(layers, i),
                    mirrored: mirrors(&inst.transform),
                    is_static: i < static_count,
                };
                if !self.insert_slot(i, inst, new_key, bounds, dequant, array) {
                    return false;
                }
                any_moved = true;
                any_look = true;
                any_sway = true;
                any_bounds = true;
            }
        }

        // 4. Truncate trailing freed slots and enforce fragmentation guard.
        let arena_len = self.arena.end as usize;
        self.order.truncate(arena_len);
        self.spheres.truncate(arena_len);
        self.transforms.truncate(arena_len);
        self.matrices.truncate(arena_len);
        self.looks.truncate(arena_len);
        if self.arena.end > 4096 && self.arena.free_total() * 2 > self.arena.end {
            return false;
        }
        if ahead_dirty {
            self.ahead.clear();
            self.ahead.extend(self.ahead_counts.keys().copied());
            og_core::sort::sort(&mut self.ahead);
        }
        for key in dirty_reach {
            if let Some(&run_idx) = self.bin_of_key.get(&key) {
                let r = &mut self.runs[run_idx];
                let first = r.first as usize;
                let end = (r.first + r.count) as usize;
                let new_reach = fold_box(None, self.spheres[first..end].iter().copied());
                if !same_box(r.reach, new_reach) {
                    r.reach = new_reach;
                    any_bounds = true;
                }
            }
        }
        if box_may_shrink {
            self.sphere_box = self
                .runs
                .iter()
                .filter_map(|r| r.reach)
                .fold(None, |acc, b| union_box(acc, Some(b)));
            any_bounds = true;
        }
        self.changed.retain(|&k| (k as usize) < arena_len);
        og_core::sort::sort(&mut self.changed);
        self.changed.dedup();
        self.revisions.structure = self.revisions.structure.wrapping_add(1);
        if any_moved {
            self.revisions.transform = self.revisions.transform.wrapping_add(1);
        }
        if any_look {
            self.revisions.look = self.revisions.look.wrapping_add(1);
        }
        if any_sway {
            self.revisions.sway = self.revisions.sway.wrapping_add(1);
        }
        if any_bounds {
            self.revisions.bounds = self.revisions.bounds.wrapping_add(1);
        }
        true
    }

    /// The same sort: recomputes what changed with the transforms; returns
    /// how many instances that was, `None` when one moved into another
    /// reflection probe's box or started or stopped mirroring its mesh
    /// (the sort is then redone).
    /// `differ`: the submitted instances that differ from those last
    /// read, when known; otherwise every one is compared.
    fn refresh(
        &mut self,
        scene: &RenderScene,
        mesh_info: &impl Fn(usize) -> MeshInfo,
        differ: Option<&[u32]>,
    ) -> Option<RefreshStats> {
        let instances = &scene.objects.instances;
        let mut moved_total = 0;
        let mut look_changed = false;
        let mut sway_changed = false;
        let mut bounds_changed = false;
        self.changed.clear();
        // In submission order against the instances as last read: one
        // that is the same, bit for bit, keeps everything derived from it,
        // so a still scene's frame reads its instances once, in order (a
        // walk through the sort's order was 13 ms of a 94,784-instance
        // town's frame).
        let candidates: &[u32] = match differ {
            Some(d) => d,
            None => {
                self.candidates_scratch.clear();
                self.candidates_scratch.extend(
                    (0..instances.len() as u32).filter(|&i| {
                        !same_instance(&self.seen[i as usize], &instances[i as usize])
                    }),
                );
                &self.candidates_scratch
            }
        };
        if candidates.is_empty() {
            return Some(RefreshStats {
                moved: 0,
                look_changed: false,
                sway_changed: false,
                bounds_changed: false,
            });
        }
        // Pre-check mirror flips before mutating any state so `patch_bins`
        // can handle mirror transitions cleanly without a full rebuild.
        for &i in candidates {
            let k = self.slots[i as usize];
            if k != u32::MAX {
                let m = &instances[i as usize].transform;
                if !same_bits(m, &self.matrices[k as usize])
                    && mirrors(m) != mirrors(&self.matrices[k as usize])
                {
                    return None;
                }
            }
        }
        let words = self.order.len().div_ceil(64);
        self.dirty_scratch.resize(words, 0);
        self.dirty_scratch.fill(0);
        for &i in candidates {
            let i = i as usize;
            let k = self.slots[i];
            if k != u32::MAX {
                self.dirty_scratch[k as usize / 64] |= 1 << (k % 64);
            } else {
                if self.seen[i].sway.to_bits() != instances[i].sway.to_bits() {
                    sway_changed = true;
                }
                self.seen[i] = instances[i];
            }
        }
        let initial_box = self.sphere_box;
        let mut next_box = initial_box;
        let mut box_may_shrink = false;
        // A bit per sorted slot keeps sparse updates sparse without
        // sorting a moving field or searching for its run per instance.
        for run in &mut self.runs {
            let bounds = mesh_info(run.mesh).0;
            let first = run.first as usize;
            let end = (run.first + run.count) as usize;
            let initial_reach = run.reach;
            let mut expanded = initial_reach;
            let mut run_may_shrink = false;
            let mut moved = 0;
            for (offset, &bits) in self.dirty_scratch[first / 64..end.div_ceil(64)]
                .iter()
                .enumerate()
            {
                let word = first / 64 + offset;
                let mut bits = bits;
                if word == first / 64 {
                    bits &= u64::MAX << (first % 64);
                }
                if word == end / 64 {
                    bits &= (1 << (end % 64)) - 1;
                }
                while bits != 0 {
                    let k = word * 64 + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    let i = self.order[k] as usize;
                    let inst = &instances[i];
                    let prev_seen = self.seen[i];
                    let fx_same = same_fx(&prev_seen.fx, &inst.fx);
                    let fx = if fx_same {
                        let t = &self.transforms[k];
                        [t.fx_packed, t.flash_rgb, t.tint_rgb]
                    } else {
                        run_look(inst, run)
                    };
                    if prev_seen.sway.to_bits() != inst.sway.to_bits() {
                        sway_changed = true;
                    }
                    if !fx_same
                        || prev_seen.material != inst.material
                        || prev_seen.material_layer != inst.material_layer
                        || prev_seen.receive_shadows != inst.receive_shadows
                    {
                        look_changed = true;
                    }
                    self.seen[i] = *inst;
                    let m = &inst.transform;
                    if same_bits(m, &self.matrices[k]) {
                        // An array run's layer, sway, whether an instance receives
                        // shadows and its look may change on their own.
                        let (meta, seen) = (run_meta(inst, run), look(inst));
                        let t = &mut self.transforms[k];
                        if meta != t.meta_bits
                            || fx != [t.fx_packed, t.flash_rgb, t.tint_rgb]
                            || seen != self.looks[k]
                        {
                            self.looks[k] = seen;
                            self.changed.push(k as u32);
                        }
                        t.meta_bits = meta;
                        t.fx_packed = fx[0];
                        t.flash_rgb = fx[1];
                        t.tint_rgb = fx[2];
                        continue;
                    }
                    if mirrors(m) != run.mirrored {
                        return None;
                    }
                    let old_sphere = self.spheres[k];
                    if let Some((lo, hi)) = initial_reach
                        && sphere_touches_box(old_sphere, lo, hi)
                    {
                        run_may_shrink = true;
                    }
                    let new_sphere = world_sphere(m, bounds);
                    self.spheres[k] = new_sphere;
                    expanded = fold_box(expanded, [new_sphere]);
                    self.transforms[k] = GpuTransform {
                        columns: match run.dequant {
                            Some(d) => gpu_columns(&(*m * d)),
                            None => gpu_columns(m),
                        },
                        meta_bits: run_meta(inst, run),
                        fx_packed: fx[0],
                        flash_rgb: fx[1],
                        tint_rgb: fx[2],
                    };
                    self.matrices[k] = *m;
                    self.looks[k] = look(inst);
                    self.changed.push(k as u32);
                    moved_total += 1;
                    moved += 1;
                }
            }
            if moved > 0 {
                // Debris sphere overrides are restored before `restore()`, so
                // `self.spheres` is clean and refolding on shrink avoids
                // recomputing `world_sphere` across the run.
                let new_reach = if run_may_shrink {
                    fold_box(None, self.spheres[first..end].iter().copied())
                } else {
                    expanded
                };
                if !same_box(initial_reach, new_reach) {
                    run.reach = new_reach;
                    bounds_changed = true;
                    if run_may_shrink
                        && let (Some(ir), Some(ib)) = (initial_reach, initial_box)
                        && box_touches_box(ir, ib)
                    {
                        box_may_shrink = true;
                    } else {
                        next_box = union_box(next_box, new_reach);
                    }
                }
            }
        }
        if box_may_shrink {
            self.sphere_box = self
                .runs
                .iter()
                .filter_map(|r| r.reach)
                .fold(None, |acc, b| union_box(acc, Some(b)));
        } else if bounds_changed {
            self.sphere_box = next_box;
        }
        Some(RefreshStats {
            moved: moved_total,
            look_changed,
            sway_changed,
            bounds_changed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_transform_layout_and_zero_identity() {
        assert_eq!(std::mem::size_of::<GpuTransform>(), 64);
        let zero = GpuTransform::default();
        assert_eq!(zero.meta_bits, 0);
        assert_eq!(zero.fx_packed, 0);
        assert_eq!(zero.flash_rgb, 0);
        assert_eq!(zero.tint_rgb, 0);
        assert_eq!(meta_bits(None, 0.0, true), 0);
        assert_eq!(fx_bits(&crate::InstanceFx::NONE, 1.0), [0, 0, 0]);
    }

    #[test]
    fn one_of_a_cross_fade_casts_throughout() {
        let of = |reveal: f32, fade_out: bool| {
            casts(
                fx_bits(
                    &crate::InstanceFx {
                        reveal,
                        fade_out,
                        ..crate::InstanceFx::NONE
                    },
                    1.0,
                )[0],
            )
        };
        assert!(of(1.0, false) && !of(0.0, false) && !of(0.0, true));
        let mut handed = 0;
        let mut before = false;
        for k in 0..=5100 {
            let share = k as f32 / 5100.0;
            let coming = of(share, false);
            assert!(coming || of(1.0 - share, true), "neither at {share}");
            handed += u32::from(coming != before);
            before = coming;
        }
        assert_eq!(handed, 1);
    }

    #[test]
    fn meta_bits_packs_layer_sway_and_shadows_independently() {
        // Array-map layer 42 AND foliage sway 1.5 AND no shadows coexist losslessly.
        let packed = meta_bits(Some(42), 1.5, false);
        assert_eq!(packed & 0xFFFF, 43); // layer + 1
        let sway_unpacked = sway(packed);
        assert!((sway_unpacked - 1.5).abs() < SWAY_MAX / 255.0);
        assert_ne!(packed & NO_RECEIVE_SHADOWS_BIT, 0);

        let with_shadows = meta_bits(Some(42), 1.5, true);
        assert_eq!(with_shadows & 0xFFFF, 43);
        assert_eq!(with_shadows & NO_RECEIVE_SHADOWS_BIT, 0);
    }

    #[test]
    fn fx_bits_preserves_full_8bit_flash_during_fade_and_outline() {
        let fx = crate::InstanceFx {
            flash: 173.0 / 255.0,
            flash_color: Vec3::new(1.0, 0.5, 0.0),
            tint: Vec3::new(0.25, 0.75, 1.0),
            outline: 19,
            reveal: 0.35,
            fade_out: true,
            grain: 0.0,
            sightlines: 5,
            seam: 0,
            join: 0,
            worn: 0x1234,
            lit: 0x5A_5A5A,
        };
        let [fx_packed, flash_rgb, tint_rgb] = fx_bits(&fx, 1.0);
        // Full 8-bit flash precision preserved even with fade + outline active!
        assert_eq!(fx_packed & 0xFF, 173);
        assert_eq!((fx_packed >> 8) & 0xFF, 20); // 1 + 19 % 255
        let hidden = (fx_packed >> 16) & 0x1FF;
        assert_eq!(hidden, fx.hidden_bits());
        assert_ne!(hidden & 256, 0); // fade_out cross bit preserved
        assert_eq!((fx_packed >> 25) & 7, 5);
        assert_eq!(flash_rgb & 0xFF_FFFF, (255 << 16) | (128 << 8));
        assert_ne!(tint_rgb & 0xFF_FFFF, 0);
        assert_eq!((flash_rgb >> 24, tint_rgb >> 24), (0x34, 0x12));
    }

    /// The lit rooms share a word with the flash's colour and with what the
    /// weather left: a flash is never read as lights, no light reaches the
    /// record's number, and one room more is another look.
    #[test]
    fn lit_rooms_give_way_to_a_flash_and_leave_the_weather_alone() {
        let lit = crate::InstanceFx {
            worn: 0x1234,
            lit: 0xFF80_0001,
            ..crate::InstanceFx::NONE
        };
        assert_eq!(fx_bits(&lit, 1.0), [0, 0x3480_0001, 0x1200_0000]);
        let flash = crate::InstanceFx {
            flash: 1.0,
            flash_color: Vec3::X,
            ..lit
        };
        assert_eq!(fx_bits(&flash, 1.0)[1], 0x34FF_0000);
        assert!(!same_fx(&lit, &crate::InstanceFx { lit: 3, ..lit }));
    }

    /// What blends into the ground still fades and dissolves as it would
    /// without: neither the shadow nor the cut takes the seam for a grain.
    #[test]
    fn a_seam_leaves_a_fade_and_a_dissolve_alone() {
        let words = |fx: crate::InstanceFx| {
            let mut scene = RenderScene::new();
            let mesh = crate::MeshHandle::from_index(0);
            let material = scene.add_material(crate::Material::default());
            scene.objects.instances = vec![Instance {
                mesh,
                material,
                transform: Mat4::IDENTITY,
                material_layer: None,
                fx,
                cast_shadows: true,
                receive_shadows: false,
                sway: SWAY_MAX,
            }];
            let mut sorted = SortedInstances::default();
            let unit_bounds: MeshInfo = (Some((Vec3::ZERO, Vec3::ONE)), false);
            let s = sorted
                .update(
                    &scene,
                    1,
                    |_| unit_bounds,
                    2,
                    |_, _| None,
                    |_| false,
                    |_| false,
                    |_| true,
                )
                .expect("valid update");
            let t = s.transforms[0];
            (t.meta_bits, t.fx_packed)
        };
        for grain in [0.0, 0.1] {
            for reveal in [0.2, 0.8, 1.0] {
                let plain = crate::InstanceFx {
                    grain,
                    reveal,
                    ..crate::InstanceFx::NONE
                };
                let (meta, fx) = words(plain);
                let (seamed, seamed_fx) = words(crate::InstanceFx {
                    seam: 11,
                    join: 5,
                    ..plain
                });
                assert_eq!(seamed_fx, fx);
                assert_eq!(seamed & !(127 << 25), meta);
                assert_eq!(((seamed >> 25) & 15, seamed >> 29), (11, 5));
                assert_eq!(casts(seamed_fx), reveal > 0.5 || grain > 0.0);
                // With its own weather, the bits are its mud's.
                let own = words(crate::InstanceFx {
                    seam: 11,
                    join: 5,
                    worn: 1,
                    ..plain
                });
                assert_eq!(own.0, meta);
            }
        }
    }

    #[test]
    fn instance_revisions_split_and_incremental_bounds() {
        let mut scene = RenderScene::new();
        let mesh = crate::MeshHandle::from_index(0);
        let mat0 = scene.add_material(crate::Material::default());
        let mat1 = scene.add_material(crate::Material::default());
        let inst = |material, pos| Instance {
            mesh,
            material,
            transform: Mat4::from_translation(pos),
            material_layer: None,
            fx: crate::InstanceFx::NONE,
            cast_shadows: true,
            receive_shadows: true,
            sway: 0.0,
        };
        scene.objects.instances = vec![
            inst(mat0, Vec3::new(0.0, 0.0, 0.0)),
            inst(mat0, Vec3::new(10.0, 0.0, 0.0)),
            inst(mat1, Vec3::new(-5.0, 0.0, 0.0)),
        ];
        let unit_bounds: MeshInfo = (Some((Vec3::ZERO, Vec3::ONE)), false);
        let mut sorted = SortedInstances::default();
        let step = |sorted: &mut SortedInstances, scene: &RenderScene| {
            let s = sorted
                .update(
                    scene,
                    1,
                    |_| unit_bounds,
                    2,
                    |_, _| None,
                    |_| false,
                    |_| false,
                    |_| true,
                )
                .expect("valid update");
            let revs = s.revisions;
            let sbox = s.sphere_box;
            sorted.restore(s.transforms, s.spheres, s.submission);
            (revs, sbox)
        };

        let (r1, box1) = step(&mut sorted, &scene);
        assert_eq!(r1.update, 1);
        assert_eq!(r1.structure, 1);
        assert_eq!(r1.material_map, 1);

        // No-op update bumps only `update`.
        let (r2, box2) = step(&mut sorted, &scene);
        assert_eq!(r2.update, r1.update + 1);
        assert_eq!(r2.structure, r1.structure);
        assert_eq!(r2.transform, r1.transform);
        assert_eq!(r2.look, r1.look);
        assert_eq!(r2.sway, r1.sway);
        assert_eq!(r2.material_map, r1.material_map);
        assert_eq!(r2.bounds, r1.bounds);
        assert_eq!(box2, box1);

        // Transform-only change (inside existing run bounds): bumps update + transform,
        // not structure/look/sway/material_map/bounds.
        scene.objects.instances[0].transform = Mat4::from_translation(Vec3::new(2.0, 0.0, 0.0));
        let (r3, box3) = step(&mut sorted, &scene);
        assert_eq!(r3.update, r2.update + 1);
        assert_eq!(r3.transform, r2.transform + 1);
        assert_eq!(r3.structure, r2.structure);
        assert_eq!(r3.look, r2.look);
        assert_eq!(r3.sway, r2.sway);
        assert_eq!(r3.material_map, r2.material_map);
        assert_eq!(r3.bounds, r2.bounds + 1); // instance 0 touched run 0's min.x -> run shrank
        // Run 0 now spans [2 - sqrt(3), 10 + sqrt(3)], run 1 still holds min.x = -5 - sqrt(3).
        assert_eq!(box3, box2);

        // Moving instance 1 inward from x=10 to x=4 shrinks both run 0 and overall sphere_box.
        scene.objects.instances[1].transform = Mat4::from_translation(Vec3::new(4.0, 0.0, 0.0));
        let (r4, box4) = step(&mut sorted, &scene);
        assert_eq!(r4.transform, r3.transform + 1);
        assert_eq!(r4.bounds, r3.bounds + 1);
        assert!(box4.unwrap().1.x < box3.unwrap().1.x - 5.0);

        // Sway-only change bumps update + sway, not transform/look/structure/bounds.
        scene.objects.instances[0].sway = 0.75;
        let (r5, _) = step(&mut sorted, &scene);
        assert_eq!(r5.update, r4.update + 1);
        assert_eq!(r5.sway, r4.sway + 1);
        assert_eq!(r5.transform, r4.transform);
        assert_eq!(r5.look, r4.look);
        assert_eq!(r5.structure, r4.structure);
        assert_eq!(r5.bounds, r4.bounds);

        // Look/fx-only change bumps update + look, not transform/sway/structure/bounds.
        scene.objects.instances[0].fx.tint = Vec3::new(0.2, 0.4, 0.6);
        let (r6, _) = step(&mut sorted, &scene);
        assert_eq!(r6.update, r5.update + 1);
        assert_eq!(r6.look, r5.look + 1);
        assert_eq!(r6.transform, r5.transform);
        assert_eq!(r6.sway, r5.sway);
        assert_eq!(r6.structure, r5.structure);
        assert_eq!(r6.bounds, r5.bounds);

        // Restoring debris-widened spheres before `restore()` prevents stale bounds.
        let mut s = sorted
            .update(
                &scene,
                1,
                |_| unit_bounds,
                2,
                |_, _| None,
                |_| false,
                |_| false,
                |_| true,
            )
            .expect("valid update");
        let saved = (0usize, s.spheres[0]);
        s.spheres[0] = (Vec3::new(500.0, 0.0, 0.0), 100.0);
        s.spheres[saved.0] = saved.1;
        sorted.restore(s.transforms, s.spheres, s.submission);
        scene.objects.instances[1].transform = Mat4::from_translation(Vec3::new(3.0, 0.0, 0.0));
        let (_, box7) = step(&mut sorted, &scene);
        assert!(box7.unwrap().1.x < 10.0);
    }

    #[test]
    fn binned_incremental_tail_add_remove_preserves_static_bins() {
        let mut scene = RenderScene::new();
        let mesh0 = crate::MeshHandle::from_index(0);
        let mesh1 = crate::MeshHandle::from_index(1);
        let mat0 = scene.add_material(crate::Material::default());
        let inst = |mesh, pos| Instance {
            mesh,
            material: mat0,
            transform: Mat4::from_translation(pos),
            material_layer: None,
            fx: crate::InstanceFx::NONE,
            cast_shadows: true,
            receive_shadows: true,
            sway: 0.0,
        };
        for i in 0..1000 {
            scene
                .objects
                .instances
                .push(inst(mesh0, Vec3::new(i as f32, 0.0, 0.0)));
        }
        scene.objects.static_count = 1000;
        scene.objects.kept = crate::KeptInstances {
            list: 1,
            from: 0,
            count: 0,
            still: false,
        };
        let unit_bounds: MeshInfo = (Some((Vec3::ZERO, Vec3::ONE)), false);
        let mut sorted = SortedInstances::default();
        let s1 = sorted
            .update(
                &scene,
                2,
                |_| unit_bounds,
                1,
                |_, _| None,
                |_| false,
                |_| false,
                |_| true,
            )
            .unwrap();
        assert!(s1.changed.is_none(), "initial frame rebuilds");
        let static_first = sorted.runs()[0].first;
        assert_eq!(sorted.runs().len(), 1);
        assert_eq!(sorted.runs()[0].count, 1000);
        sorted.restore(s1.transforms, s1.spheres, s1.submission);

        // Append 1 dynamic instance at tail (1000 -> 1001).
        scene
            .objects
            .instances
            .push(inst(mesh1, Vec3::new(50.0, 5.0, 0.0)));
        scene.objects.kept = crate::KeptInstances {
            list: 2,
            from: 1,
            count: 1000,
            still: true,
        };
        let s2 = sorted
            .update(
                &scene,
                2,
                |_| unit_bounds,
                1,
                |_, _| None,
                |_| false,
                |_| false,
                |_| true,
            )
            .unwrap();
        assert!(s2.changed.is_some(), "tail add must patch incrementally");
        assert_eq!(sorted.runs().len(), 2);
        assert_eq!(sorted.runs()[0].first, static_first);
        assert_eq!(sorted.runs()[0].count, 1000);
        assert_eq!(sorted.runs()[1].count, 1);
        assert!(sorted.runs().windows(2).all(|w| w[0].first < w[1].first));
        for r in sorted.runs() {
            for k in r.first..r.first + r.count {
                assert_ne!(s2.submission[k as usize], u32::MAX);
            }
        }
        sorted.restore(s2.transforms, s2.spheres, s2.submission);

        // Remove tail dynamic instance (1001 -> 1000).
        scene.objects.instances.pop();
        scene.objects.kept = crate::KeptInstances {
            list: 3,
            from: 2,
            count: 1000,
            still: true,
        };
        let s3 = sorted
            .update(
                &scene,
                2,
                |_| unit_bounds,
                1,
                |_, _| None,
                |_| false,
                |_| false,
                |_| true,
            )
            .unwrap();
        assert!(s3.changed.is_some(), "tail remove must patch incrementally");
        assert_eq!(sorted.runs().len(), 1);
        assert_eq!(sorted.runs()[0].first, static_first);
        assert_eq!(sorted.runs()[0].count, 1000);
        assert_eq!(s3.submission.len(), 1000);
        sorted.restore(s3.transforms, s3.spheres, s3.submission);
    }

    #[test]
    fn binned_incremental_key_moves_and_static_split() {
        let mut scene = RenderScene::new();
        let mesh = crate::MeshHandle::from_index(0);
        let mat = scene.add_material(crate::Material::default());
        let inst = |pos| Instance {
            mesh,
            material: mat,
            transform: Mat4::from_translation(pos),
            material_layer: None,
            fx: crate::InstanceFx::NONE,
            cast_shadows: true,
            receive_shadows: true,
            sway: 0.0,
        };
        for i in 0..1000 {
            scene
                .objects
                .instances
                .push(inst(Vec3::new(i as f32, 0.0, 0.0)));
        }
        scene.objects.static_count = 990;
        let unit_bounds: MeshInfo = (Some((Vec3::ZERO, Vec3::ONE)), false);
        let mut sorted = SortedInstances::default();
        let run_step = |sorted: &mut SortedInstances, scene: &RenderScene| {
            let s = sorted
                .update(
                    scene,
                    1,
                    |_| unit_bounds,
                    1,
                    |_, _| None,
                    |_| false,
                    |_| false,
                    |_| true,
                )
                .unwrap();
            let was_inc = s.changed.is_some();
            sorted.restore(s.transforms, s.spheres, s.submission);
            was_inc
        };

        assert!(!run_step(&mut sorted, &scene));
        // Static and dynamic instances sharing (mesh, material) split into 2 distinct runs.
        assert_eq!(sorted.runs().len(), 2);
        let static_run = sorted.runs().iter().find(|r| r.is_static).unwrap();
        let dyn_run = sorted.runs().iter().find(|r| !r.is_static).unwrap();
        assert_eq!(static_run.count, 990);
        assert_eq!(dyn_run.count, 10);
        let static_first = static_run.first;

        // Flip cast_shadows on 1 dynamic instance -> incremental bin move.
        scene.objects.instances[995].cast_shadows = false;
        assert!(run_step(&mut sorted, &scene));
        assert_eq!(sorted.runs().len(), 3);
        assert_eq!(
            sorted.runs().iter().find(|r| r.is_static).unwrap().first,
            static_first
        );

        // Flip revealing (sightlines) -> incremental bin move.
        scene.objects.instances[995].fx.sightlines = 1;
        assert!(run_step(&mut sorted, &scene));

        // Flip mirrors (negative determinant) -> incremental bin move.
        scene.objects.instances[995].transform = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
        assert!(run_step(&mut sorted, &scene));

        // Hide -> enters ahead; unhide -> leaves ahead.
        scene.objects.instances[995].fx.reveal = 0.0;
        assert!(run_step(&mut sorted, &scene));
        assert_eq!(sorted.ahead().len(), 1);
        scene.objects.instances[995].fx.reveal = 1.0;
        assert!(run_step(&mut sorted, &scene));
        assert!(sorted.ahead().is_empty());
    }

    #[test]
    fn what_was_whole_stays_whole_until_its_fade_is_made() {
        let mut scene = RenderScene::new();
        let material = scene.add_material(crate::Material::default());
        let inst = Instance {
            mesh: crate::MeshHandle::from_index(0),
            material,
            transform: Mat4::IDENTITY,
            material_layer: None,
            fx: crate::InstanceFx::NONE,
            cast_shadows: true,
            receive_shadows: true,
            sway: 0.0,
        };
        scene.objects.instances = vec![inst; 40];
        let hide = |i: &mut Instance, reveal: f32| i.fx.reveal = reveal;
        hide(&mut scene.objects.instances[1], 0.0);
        let mut sorted = SortedInstances::default();
        // The hidden steps each of the first instances is drawn with, by
        // whether its run fades; none where it is not drawn.
        let mut step = |scene: &RenderScene, made: bool| {
            let s = sorted
                .update(
                    scene,
                    1,
                    |_| (Some((Vec3::ZERO, Vec3::ONE)), false),
                    1,
                    |_, _| None,
                    |_| false,
                    |_| false,
                    |_| made,
                )
                .unwrap();
            let seen = [0, 1, 2].map(|i| {
                let k = s.submission.iter().position(|&s| s == i)? as u32;
                let run = (sorted.runs().iter())
                    .find(|r| (r.first..r.first + r.count).contains(&k))
                    .unwrap();
                Some((
                    run.reveal,
                    (s.transforms[k as usize].fx_packed >> 16) & 0xFF,
                ))
            });
            let awaited = sorted.awaited().len();
            sorted.restore(s.transforms, s.spheres, s.submission);
            (seen, awaited)
        };
        let whole = Some((false, 0));
        // In no picture yet, they stay out of it until they can be drawn,
        // though no instance changed when they can.
        assert_eq!(step(&scene, false), ([None; 3], 1));
        assert_eq!(step(&scene, true), ([whole, None, whole], 0));
        // The second was not in the picture: whole, it would jump into it.
        hide(&mut scene.objects.instances[0], 0.8);
        hide(&mut scene.objects.instances[1], 0.2);
        assert_eq!(step(&scene, false), ([whole, None, whole], 1));
        hide(&mut scene.objects.instances[0], 0.6);
        assert_eq!(step(&scene, false), ([whole, None, whole], 1));
        // Made, though the instance itself did not change.
        let (part, hidden) = (Some((true, 102)), Some((true, 204)));
        assert_eq!(step(&scene, true), ([part, hidden, whole], 0));
        // Faded out while it was held, it is not drawn.
        hide(&mut scene.objects.instances[2], 0.5);
        assert_eq!(step(&scene, false), ([part, hidden, whole], 1));
        hide(&mut scene.objects.instances[2], 0.0);
        assert_eq!(step(&scene, false), ([part, hidden, None], 0));
    }

    #[test]
    fn a_model_waits_for_all_its_parts_unless_one_can_never_be_made() {
        let mut scene = RenderScene::new();
        let materials = [(); 3].map(|()| scene.add_material(crate::Material::default()));
        // `name` of a part, and the material it draws with.
        let set = |scene: &mut RenderScene, parts: &[(u64, u32, usize)]| {
            let inst = |&(_, _, m): &(u64, u32, usize)| Instance {
                mesh: crate::MeshHandle::from_index(0),
                material: materials[m],
                transform: Mat4::IDENTITY,
                material_layer: None,
                fx: crate::InstanceFx::NONE,
                cast_shadows: true,
                receive_shadows: true,
                sway: 0.0,
            };
            scene.objects.instances = parts.iter().map(inst).collect();
            scene.objects.instance_keys = parts.iter().map(|p| (p.0, p.1)).collect();
        };
        let mut sorted = SortedInstances::default();
        // The names drawn, with the pipelines of the first `made` materials.
        let mut step = |scene: &RenderScene, made: usize, idle: bool| {
            sorted.begin_models(scene, idle, |_| true);
            let s = sorted
                .update(
                    scene,
                    1,
                    |_| (Some((Vec3::ZERO, Vec3::ONE)), false),
                    3,
                    |_, _| None,
                    |_| false,
                    |_| false,
                    |d| d.what.material < made,
                )
                .unwrap();
            let slots = s.submission.iter().filter(|&&i| i != u32::MAX);
            let mut drawn: Vec<_> =
                (slots.map(|&i| scene.objects.instance_keys[i as usize])).collect();
            drawn.sort_unstable();
            sorted.restore(s.transforms, s.spheres, s.submission);
            drawn
        };
        set(&mut scene, &[(1, 0, 0), (1, 1, 0)]);
        assert_eq!(step(&scene, 1, false), [(1, 0), (1, 1)]);
        // Listed before one already drawn, in the places it was drawn from.
        let both = [(2, 0, 0), (2, 1, 1), (3, 0, 0), (1, 0, 0), (1, 1, 0)];
        set(&mut scene, &both);
        for _ in 0..50 {
            assert_eq!(step(&scene, 1, false), [(1, 0), (1, 1), (3, 0)]);
        }
        let all = [(1, 0), (1, 1), (2, 0), (2, 1), (3, 0)];
        assert_eq!(step(&scene, 2, false), all);
        // A part drawn before stays when another is given what is not made.
        set(
            &mut scene,
            &[(2, 0, 0), (2, 1, 2), (3, 0, 0), (1, 0, 0), (1, 1, 0)],
        );
        assert_eq!(step(&scene, 2, false), [(1, 0), (1, 1), (2, 0), (3, 0)]);
        // Nothing left to compile or upload, and still not made.
        set(&mut scene, &[(4, 0, 0), (4, 1, 2), (4, 2, 1)]);
        assert_eq!(step(&scene, 2, true), []);
        let shown = (0..20).position(|_| step(&scene, 2, true) == [(4, 0), (4, 2)]);
        assert!(shown.is_some_and(|n| n > 1), "{shown:?}");
        assert_eq!(step(&scene, 3, true), [(4, 0), (4, 1), (4, 2)]);
    }

    #[test]
    fn binned_compaction_triggers_rebuild_when_over_half_free_above_threshold() {
        let mut scene = RenderScene::new();
        let mesh0 = crate::MeshHandle::from_index(0);
        let mesh1 = crate::MeshHandle::from_index(1);
        let mat = scene.add_material(crate::Material::default());
        let inst = |mesh, pos| Instance {
            mesh,
            material: mat,
            transform: Mat4::from_translation(pos),
            material_layer: None,
            fx: crate::InstanceFx::NONE,
            cast_shadows: true,
            receive_shadows: true,
            sway: 0.0,
        };
        // Put 10 instances of `mesh1` first and 4100 instances of `mesh0` at the tail.
        // Because `mesh0 < mesh1`, `rebuild()` places `mesh0` at `0..4100` and `mesh1` at `4100..4110`.
        for i in 0..10 {
            scene
                .objects
                .instances
                .push(inst(mesh1, Vec3::new(i as f32, 1.0, 0.0)));
        }
        for i in 0..4100 {
            scene
                .objects
                .instances
                .push(inst(mesh0, Vec3::new(i as f32, 0.0, 0.0)));
        }
        scene.objects.kept = crate::KeptInstances {
            list: 1,
            from: 0,
            count: 0,
            still: false,
        };
        let unit_bounds: MeshInfo = (Some((Vec3::ZERO, Vec3::ONE)), false);
        let mut sorted = SortedInstances::default();
        let s1 = sorted
            .update(
                &scene,
                2,
                |_| unit_bounds,
                1,
                |_, _| None,
                |_| false,
                |_| false,
                |_| true,
            )
            .unwrap();
        sorted.restore(s1.transforms, s1.spheres, s1.submission);
        // Drain `mesh0` incrementally in small tail batches until the entire 4100-slot
        // leading bin is freed while `mesh1` remains at `4100..4110` (`end = 4110 > 4096`,
        // `free_total = 4100`, `free_total * 2 > end`), triggering compaction via rebuild.
        let mut list = 1u64;
        let mut compacted = false;
        while scene.objects.instances.len() > 10 {
            let cur = scene.objects.instances.len();
            let remove = ((cur / 5).max(1)).min(cur - 10);
            scene.objects.instances.truncate(cur - remove);
            list += 1;
            scene.objects.kept = crate::KeptInstances {
                list,
                from: list - 1,
                count: scene.objects.instances.len(),
                still: true,
            };
            let s = sorted
                .update(
                    &scene,
                    2,
                    |_| unit_bounds,
                    1,
                    |_, _| None,
                    |_| false,
                    |_| false,
                    |_| true,
                )
                .unwrap();
            if scene.objects.instances.len() == 10 {
                compacted = s.changed.is_none();
                assert_eq!(s.submission.len(), 10);
            } else {
                assert!(
                    s.changed.is_some(),
                    "intermediate tail drain must stay incremental"
                );
            }
            sorted.restore(s.transforms, s.spheres, s.submission);
        }
        assert!(
            compacted,
            "high fragmentation above 4096 must compact via rebuild"
        );
    }
}
