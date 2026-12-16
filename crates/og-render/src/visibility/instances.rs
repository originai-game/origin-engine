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
///   flag (`0` = receives shadows, `1` = unshadowed).
/// - `fx_packed`: `[0..8]` flash amount (`unorm8`, full 8-bit precision even
///   during fade), `[8..16]` outline group (`0` = none, `1..=255`), `[16..24]`
///   hidden fade steps (`0..=255`), `[24]` cross-fade out flag.
/// - `flash_rgb`: flash colour `8:8:8` in low 24 bits.
/// - `tint_rgb`: tint distance from white `8:8:8` in low 24 bits (`0` = white).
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
pub(crate) fn fx_bits(fx: &crate::InstanceFx) -> [u32; 3] {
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
        0
    };
    let group = match fx.outline {
        0 => 0u32,
        g => 1 + g % 255,
    } & 0xFF;
    // Bits [16..24]: hidden steps (0..=255); bit [24]: fade_cross (bit 8 of hidden_bits).
    let hidden = fx.hidden_bits() & 0x1FF;
    let fx_packed = flash_q | (group << 8) | (hidden << 16) | (u32::from(fx.sightlines) << 25);
    let tint_rgb = pack_rgb(Vec3::ONE - fx.tint.clamp(Vec3::ZERO, Vec3::ONE));
    [fx_packed, flash_rgb, tint_rgb]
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
    /// Its instances' three.js layer mask ([`RenderScene::instance_layers`]):
    /// a camera draws the run when the masks share a bit (`views.rs`).
    pub layers: u32,
    pub first: u32,
    pub count: u32,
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
    let [fx_packed, flash_rgb, tint_rgb] = fx_bits(&inst.fx);
    t.meta_bits = run_meta(inst, run);
    t.fx_packed = fx_packed;
    t.flash_rgb = flash_rgb;
    t.tint_rgb = tint_rgb;
    t
}

/// An instance's [`GpuTransform::meta_bits`] in `run`.
fn run_meta(inst: &Instance, run: &Run) -> u32 {
    let layer = if run.array { inst.material_layer } else { None };
    meta_bits(layer, inst.sway, inst.receive_shadows)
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
#[derive(Default)]
pub(crate) struct SortedInstances {
    /// The scene they came from (a cache is per scene).
    scene: u64,
    /// Per submitted instance, its (mesh, material) indices, its caster
    /// and fading flags ([`run_flags`]) and layer mask.
    keys: Vec<(u32, u32, u8, u32)>,
    /// Per drawn mesh the runs were built with: its index, local bounds
    /// and whether it was empty (an empty mesh's instances are dropped).
    meshes: Vec<(usize, MeshInfo)>,
    runs: Vec<Run>,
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

/// A run's [`Run::dequant`]: none for one fading in, which draws its
/// mesh's f32 vertices (the compact shadow pipeline has no fragment to
/// cut).
fn run_dequant(
    dequant: &impl Fn(usize, usize) -> Option<Mat4>,
    mesh: usize,
    material: usize,
    reveal: bool,
) -> Option<Mat4> {
    if reveal {
        None
    } else {
        dequant(mesh, material)
    }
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

/// What an instance's key holds of its flags: bit 0 that it casts
/// shadows, bit 1 that it is fading in, bit 2 that it is still hidden,
/// bit 3 that it sits in the leading static partition (`i < static_count`).
fn run_flags(inst: &Instance, is_static: bool) -> u8 {
    u8::from(inst.cast_shadows)
        | (u8::from(revealing(inst)) << 1)
        | (u8::from(hidden(inst)) << 2)
        | (u8::from(is_static) << 3)
}

/// What a still hidden instance will draw with once its fade starts: the
/// frame starts the pipelines of its run, fading in and whole, without
/// waiting for them or drawing it (`Renderer::ahead_batches`), so the
/// frame that first shows it compiles nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
fn same_transform(a: &Mat4, b: &Mat4) -> bool {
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
            f.reveal.to_bits(),
            u32::from(f.sightlines) | (u32::from(f.fade_out) << 8),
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

    /// The frame's sorted instances, from the last frame's where they still
    /// hold. Fails on an instance whose mesh or material index is not below
    /// `meshes` / `materials` (the renderer's copies of the scene's);
    /// `mesh` describes the mesh at an index below `meshes`, `dequant` a
    /// (mesh, material) run's [`Run::dequant`], `array` whether a material
    /// samples texture arrays ([`Run::array`]), `skip` whether a material's
    /// instances are left out (a wireframe material, `lines.rs`).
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
    ) -> Result<Sorted, RenderError> {
        let instances = &scene.objects.instances;
        let n = instances.len();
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
        let static_same = self.last_static_count == static_count;
        let keyed = same
            && self.seen.len() == n
            && self.slots.len() == n
            && table_same
            && layers_same
            && static_same
            && self.keyed.2 == meshes;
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
        // transform. A still town of 94,865 instances walked them four
        // times a frame for these (the keys, the refresh, the motion
        // test, the sway kept for the next frame).
        // The instances the producer promises are the list last read
        // (`SceneObjects::kept`, minus `SceneObjects::dirty_instances`) are
        // not compared, nor, when it promises they did not move, tested for
        // motion.
        let kept = scene.objects.kept;
        let same_frame = keyed && kept.list != 0 && kept.list == self.list;
        let from_last = keyed && kept.from != 0 && kept.from == self.list;
        let vouched = if same_frame {
            n
        } else if from_last {
            kept.count.min(n)
        } else {
            0
        };
        self.list = kept.list;
        let previous = &scene.objects.previous_transforms;
        let prev_len = previous.len();
        let previous = (prev_len == n).then_some(previous.as_slice());
        let mut objects_moved = false;
        let mut differ = std::mem::take(&mut self.differ_scratch);
        differ.clear();
        if same_frame {
            if self.last_prev_len == prev_len {
                objects_moved = self.last_objects_moved;
            } else if let Some(p) = previous {
                objects_moved = p
                    .iter()
                    .zip(instances)
                    .any(|(p, i)| !same_transform(p, &i.transform));
            }
        } else if keyed {
            if from_last {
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
            for (i, (a, b)) in self.seen.iter().zip(instances).enumerate().skip(vouched) {
                if !same_instance(a, b) {
                    differ.push(i as u32);
                }
                if !objects_moved && let Some(p) = previous {
                    objects_moved = !same_transform(&p[i], &b.transform);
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
        self.keys.resize(n, (u32::MAX, u32::MAX, 1, 1));
        let key_result = {
            let (keys, table) = (&mut self.keys, &self.keyed.0);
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
                let k = (
                    k.0 as u32,
                    table[k.1],
                    run_flags(inst, i < static_count),
                    crate::views::layer_of(layers, i),
                );
                if *key != k {
                    *key = k;
                    same = false;
                }
                Ok(())
            };
            if keyed {
                differ.iter().try_for_each(|&i| check_one(i as usize))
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
        let same_dequant = |a: Option<Mat4>, b: Option<Mat4>| match (a, b) {
            (Some(a), Some(b)) => same_bits(&a, &b),
            (a, b) => a.is_none() && b.is_none(),
        };
        same = same
            && self.meshes.iter().all(|&(m, info)| mesh(m) == info)
            && self.runs.iter().all(|r| {
                same_dequant(
                    r.dequant,
                    run_dequant(&dequant, r.mesh, r.material, r.reveal),
                ) && r.array == array(r.material)
            })
            && self.transforms.len() == self.order.len()
            && self.spheres.len() == self.order.len();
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
        same = same && self.seen.len() == n && self.slots.len() == n;
        let still = same && keyed && differ.is_empty();
        // An instance that mirrors as it did not sorts again.
        let refreshed = if same {
            self.refresh(scene, &mesh, keyed.then_some(differ.as_slice()))
        } else {
            None
        };
        self.differ_scratch = differ;
        let rebuilt = refreshed.is_none();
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
        } else {
            self.rebuild(scene, &mesh, &dequant, &array);
            self.revisions.structure = self.revisions.structure.wrapping_add(1);
            self.revisions.transform = self.revisions.transform.wrapping_add(1);
            self.revisions.look = self.revisions.look.wrapping_add(1);
            self.revisions.sway = self.revisions.sway.wrapping_add(1);
            self.revisions.bounds = self.revisions.bounds.wrapping_add(1);
        }
        if rebuilt || !self.changed.is_empty() {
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
        for ((&slot, inst), seen) in self.slots.iter().zip(&scene.objects.instances).zip(seen) {
            if slot != u32::MAX {
                continue;
            }
            let material = drawn(scene, &self.params_moved, inst.material.index()) as u32;
            *seen = if self.skipped.binary_search(&material).is_ok() {
                crate::Culled::Lines
            } else if hidden(inst) {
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
        let mut order: Vec<usize> = (0..instances.len()).collect();
        // Stable: instances of one batch keep their submission order. A
        // (mesh, material) pair's casters come first, then each layer mask
        // a run of its own (a camera draws or skips a run whole).
        let layers = |i: usize| crate::views::layer_of(&scene.objects.instance_layers, i);
        og_core::sort::sort_by_key(&mut order, |&i| {
            let inst = &instances[i];
            (
                inst.mesh,
                drawn(scene, &self.params_moved, inst.material.index()),
                !inst.cast_shadows,
                revealing(inst),
                layers(i),
                mirrors(&inst.transform),
                !(i < static_count),
            )
        });
        self.order.clear();
        self.matrices.clear();
        self.spheres.clear();
        self.transforms.clear();
        self.looks.clear();
        self.runs.clear();
        self.ahead.clear();
        self.meshes.clear();
        self.seen.clear();
        self.seen.extend_from_slice(instances);
        self.slots.clear();
        self.slots.resize(instances.len(), u32::MAX);
        for &i in &order {
            let inst = &instances[i];
            let (mesh, material, cast, reveal, mask, mirrored, is_static) = (
                inst.mesh.index(),
                drawn(scene, &self.params_moved, inst.material.index()),
                inst.cast_shadows,
                revealing(inst),
                layers(i),
                mirrors(&inst.transform),
                i < static_count,
            );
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
                if !self.ahead.contains(&ahead) {
                    self.ahead.push(ahead);
                }
                continue;
            }
            match self.runs.last_mut() {
                Some(r)
                    if r.mesh == mesh
                        && r.material == material
                        && r.cast == cast
                        && r.reveal == reveal
                        && r.layers == mask
                        && r.mirrored == mirrored
                        && r.is_static == is_static =>
                {
                    r.count += 1
                }
                _ => self.runs.push(Run {
                    mesh,
                    material,
                    cast,
                    reveal,
                    layers: mask,
                    first: self.order.len() as u32,
                    count: 1,
                    dequant: run_dequant(dequant, mesh, material, reveal),
                    array: array(material),
                    mirrored,
                    is_static,
                    reach: None,
                }),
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
        self.sphere_box = fold_box(None, self.spheres.iter().copied());
        self.order.len()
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
                        fx_bits(&inst.fx)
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
        assert_eq!(fx_bits(&crate::InstanceFx::NONE), [0, 0, 0]);
    }

    #[test]
    fn meta_bits_packs_layer_sway_and_shadows_independently() {
        // Array-map layer 42 AND foliage sway 1.5 AND no shadows coexist losslessly.
        let packed = meta_bits(Some(42), 1.5, false);
        assert_eq!(packed & 0xFFFF, 43); // layer + 1
        let sway_unpacked = ((packed >> 16) & 0xFF) as f32 * (SWAY_MAX / 255.0);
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
            sightlines: 5,
        };
        let [fx_packed, flash_rgb, tint_rgb] = fx_bits(&fx);
        // Full 8-bit flash precision preserved even with fade + outline active!
        assert_eq!(fx_packed & 0xFF, 173);
        assert_eq!((fx_packed >> 8) & 0xFF, 20); // 1 + 19 % 255
        let hidden = (fx_packed >> 16) & 0x1FF;
        assert_eq!(hidden, fx.hidden_bits());
        assert_ne!(hidden & 256, 0); // fade_out cross bit preserved
        assert_eq!(fx_packed >> 25, 5);
        assert_eq!(flash_rgb, (255 << 16) | (128 << 8));
        assert_ne!(tint_rgb, 0);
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
}
