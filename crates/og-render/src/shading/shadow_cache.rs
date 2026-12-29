//! Static shadow caching: a shadow layer whose
//! view stands still keeps what its static casters drew, and a frame draws
//! only what moves over it.
//!
//! The split follows Unreal's virtual shadow maps' separate static cache
//! and HDRP's mixed cached shadows: casters that stood still for
//! [`QUIET_FRAMES`] frames are *static* and drawn into a layer once; the
//! frame restores that and draws the *dynamic* casters over it (moving
//! instances, skinned casters, swaying cover copies, grass, foliage where
//! its sway shows). A static caster that appears, goes,
//! starts or stops moving invalidates only the layers its sphere reaches
//! (Unreal's per-primitive invalidation), and a layer whose view changed
//! (its light, its cascade's fit) draws everything at once as before.
//! Terrains are static casters by part (each clipmap level and stamp,
//! [`ShadowCache::terrain`]): an edit, a streamed page or lying snow
//! invalidates the layers the part reaches.
//!
//! A caster that only turned to another level of detail, and a terrain's
//! levels that slid along with the camera, are the same surface drawn more
//! or less finely: a layer they reach falls *behind*, and is drawn again
//! once none has turned for [`QUIET_FRAMES`] frames, after [`BEHIND_FRAMES`]
//! at the latest, one layer a frame. A cascade seldom waits as long: its view
//! moves once the camera has walked a sixteenth of what it shades, and until
//! then the error a level was picked for has hardly grown.
//!
//! Follow a caster by entity and part when known, then by what draws its
//! shadow. A level of detail that came or went shifts every index after it
//! without moving those casters. Batches are the unit of
//! the split: an instance that moves makes its whole batch (mesh and
//! material) dynamic while it moves. A layer's content lives in the live
//! shadow array, which the lit shaders read; the static content a layer
//! needs back under an overlay is kept in a texture of its own and put
//! back by the overlay's pass (`shadow_keep.rs`). That costs a fullscreen
//! draw a frame, so a layer under an overlay is kept only when its static
//! casters cost more than that to draw ([`KEEP_TEXELS_PER_TRIANGLE`]):
//! a terrain, a crowd or a meadow over a few props draws in one pass.
//! Rendering never feeds back into the simulation: the cache only decides
//! what a frame redraws.
//!
//! The rule: whatever a vertex shader moves without its instance's
//! transform changing is dynamic. The skinned casters (joints and morph
//! targets: morphed meshes draw only as skinned instances), cover copies
//! that sway (a still cover's chunks are static parts, as the terrain's),
//! and og.CoverBlades's shadow (the first cascade) draw over
//! every layer they reach, every frame; so does an instance batch with a
//! material shader, whose vertex hook may displace it with the clock, and a
//! blended or transmissive one always (its alpha-hashed texels turn every
//! frame for TAA to average). A new kind of vertex deformation joins one
//! of the two.
//!
//! Foliage that sways in a wind (`BatchInfo::sways`; a model with og.Model.sway
//! 0 stands still in any) is the exception, layer by layer ([`sway_hold`]): a
//! fine layer draws it over the kept casters each frame, a coarse one keeps it
//! among them for as long as it sways less than the layer's texels show, and
//! the far static view holds it at all.

use glam::Vec3;

use crate::frame::Frustum;

/// Frames an instance must stand still before its shadow joins a cached
/// layer: a caster moving on alternate frames stays dynamic instead of
/// invalidating its layers twice a cycle.
pub(crate) const QUIET_FRAMES: u8 = 8;

/// The most frames a layer goes on showing its casters at levels of detail
/// they have turned from, while others keep turning.
const BEHIND_FRAMES: u64 = 30;

/// How fast a crown's edge moves (m/s) per metre of its height and unit of
/// the most the wind leans it ([`crate::wind_field::lean_cap`]):
/// foliage_sway.wgsl's trunk, branch and leaf swings together.
const SWAY_RATE: f32 = 0.1;

/// The texels of a layer a crown may sway before its shadow is drawn again:
/// about what the shadow filter blurs.
const SWAY_TEXELS: f32 = 2.0;

/// The least seconds a layer keeps swaying foliage for; one its sway shows in
/// sooner draws it each frame, which costs less than drawing everything as
/// often.
const SWAY_HOLD: f32 = 0.1;

/// Seconds at [`SWAY_RATE`] that come to all a crown ever moves by: its trunk
/// and branches from upright to the strongest gust's lean, swinging about it.
const SWAY_SPAN: f32 = 4.0;

/// What a layer does with the foliage swaying in it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Swaying {
    /// None reaches it.
    #[default]
    None,
    /// Drawn over the kept casters each frame.
    Over,
    /// Kept among them for so many seconds.
    Kept(f64),
}

/// How long (s) a layer of `texel` metres keeps foliage up to `height` metres
/// tall that leans by `lean` at most: infinite where all of it hides
/// in its texels, `None` where it draws it over the kept casters each frame.
pub(crate) fn sway_hold(texel: f32, height: f32, lean: f32) -> Option<f64> {
    let hold = SWAY_TEXELS * texel / (SWAY_RATE * lean * height).max(1e-6);
    if hold >= SWAY_SPAN {
        Some(f64::INFINITY)
    } else {
        (hold >= SWAY_HOLD).then_some(f64::from(hold))
    }
}

/// How many texels of a layer one static triangle is worth: a layer under
/// an overlay is kept only when drawing its static casters again costs
/// more than putting the kept layer back, one fullscreen draw
/// (`shadow_keep.rs`). A terrain or a crowd over a few static props is
/// then one pass, as if nothing were cached.
pub(crate) const KEEP_TEXELS_PER_TRIANGLE: u64 = 64;

/// The most dynamic casters whose spheres decide per layer whether it
/// needs an overlay; past it every layer takes one.
pub(crate) const MAX_TESTED_DYNAMIC: usize = 256;

/// Something the layers hold the shadow of: what that is drawn from,
/// hashed, the surface it shows (the same at every level of detail) and
/// its world sphere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Part {
    pub hash: u64,
    pub surface: u64,
    pub sphere: (Vec3, f32),
}

/// One submitted instance as last seen.
#[derive(Clone, Copy, Debug, Default)]
struct Tracked {
    /// What its shadow is drawn from ([`instance_hash`]), and the same at
    /// its finest level of detail ([`InstanceHashes::surfaces`]).
    hash: u64,
    surface: u64,
    /// Frames its surface has been the same, up to [`QUIET_FRAMES`].
    quiet: u8,
    /// What the layers hold of it while it is among the cached (static)
    /// casters.
    cached: Option<Part>,
    /// Its mesh's triangles: what drawing its shadow again costs.
    triangles: u32,
    /// Foliage the wind moves ([`BatchInfo::sways`]).
    sways: bool,
    /// Drawn at least once (`hash` holds something).
    seen: bool,
}

/// What one shadow layer (a cascade or a local face, by its shadow slot)
/// holds.
#[derive(Clone, Copy, Debug, Default)]
struct Layer {
    /// The view it was last drawn with ([`view_key`]), and the frame.
    key: Option<u64>,
    frame: u64,
    /// The drawn clock when its static casters were last drawn, and what it
    /// did with the swaying foliage.
    drawn: f64,
    swaying: Swaying,
    /// It was drawn with that view the frame before too.
    still: bool,
    /// The live layer holds the static casters alone.
    live_pure: bool,
    /// The layer's cache texture holds them.
    cached: bool,
    /// Whether its static casters are worth keeping under an overlay
    /// ([`KEEP_TEXELS_PER_TRIANGLE`]), while its view and they hold;
    /// `None`: not counted since.
    worth: Option<bool>,
    /// The first and the last frame a caster it holds turned to another
    /// level of detail, since it was drawn.
    behind: Option<(u64, u64)>,
}

/// What a frame does for one shadow layer, in order: draw its static
/// casters (clearing the layer), copy the layer into its kept texture,
/// then one pass that puts the kept texture back and draws the dynamic
/// casters over it (`restore` alone: the kept texture back, nothing over
/// it). `draw_static` with `overlay` and without `save` is one pass of
/// every caster (the layer is not kept); nothing set is a layer held as
/// it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Plan {
    pub draw_static: bool,
    pub save: bool,
    pub restore: bool,
    pub overlay: bool,
}

impl Plan {
    /// Every caster in one pass, nothing cached (the uncached path).
    pub(crate) const ALL: Plan = Plan {
        draw_static: true,
        save: false,
        restore: false,
        overlay: true,
    };

    /// Whether the layer's static casters come from the cache.
    pub(crate) fn cached(&self) -> bool {
        !self.draw_static
    }

    /// Whether the layer is drawn in one pass of every caster.
    pub(crate) fn single(&self) -> bool {
        self.draw_static && self.overlay && !self.save
    }

    /// Whether the layer's dynamic casters are drawn over its kept static
    /// ones.
    pub(crate) fn over_kept(&self) -> bool {
        self.overlay && !self.single()
    }

    /// Whether the frame reads or writes the layer's kept texture.
    pub(crate) fn keeps(&self) -> bool {
        self.save || self.restore || self.over_kept()
    }
}

/// The frame's split: per batch whether it is drawn over every cached
/// layer, and the spheres that invalidate them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Split {
    pub dynamic: Vec<bool>,
    /// The dynamic casters' spheres (all of them while at most
    /// [`MAX_TESTED_DYNAMIC`], else `None`: every layer takes an overlay).
    pub moving: Option<Vec<(Vec3, f32)>>,
    /// Whether any static caster is drawn this frame (without one nothing
    /// is cached).
    pub any_static: bool,
}

/// A batch as the split reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BatchInfo {
    pub first: u32,
    pub count: u32,
    pub cast: bool,
    /// One instance's triangles.
    pub triangles: u32,
    /// Dynamic whatever its instances do (a material shader's clock).
    pub always_dynamic: bool,
    /// Foliage that sways in the wind: each layer keeps it or draws it over
    /// what it keeps ([`sway_hold`]).
    pub sways: bool,
}

/// The batches a [`Split`] draws over the cached layers, asked as a layer's
/// lists ask, by a batch's first instance and count: a table over the first
/// instances, so each ask is one load. A binary search of the dynamic
/// batches' sorted firsts, per batch, layer and list, was most of the
/// cascades' list building (engine s108). A batch without instances is never
/// dynamic, nor is a first past the last dynamic batch's.
#[derive(Debug, Default)]
pub(crate) struct DynamicFirsts(Vec<bool>);

impl DynamicFirsts {
    /// From each batch's `(first, count, dynamic)` ([`Split::dynamic`]).
    pub(crate) fn new(
        batches: impl IntoIterator<Item = (u32, u32, bool)> + Clone,
    ) -> DynamicFirsts {
        let dynamic = |(_, count, dynamic): &(u32, u32, bool)| *dynamic && *count > 0;
        let len = batches
            .clone()
            .into_iter()
            .filter(dynamic)
            .map(|(first, _, _)| first as usize + 1)
            .max()
            .unwrap_or(0);
        let mut at = vec![false; len];
        for (first, _, _) in batches.into_iter().filter(dynamic) {
            at[first as usize] = true;
        }
        DynamicFirsts(at)
    }

    /// Whether the batch of these instances is a dynamic one.
    pub(crate) fn contains(&self, first: u32, count: u32) -> bool {
        count > 0 && self.0.get(first as usize).copied().unwrap_or(false)
    }
}

/// The renderer's static shadow cache state (the textures stay with the
/// renderer).
#[derive(Debug, Default)]
pub(crate) struct ShadowCache {
    instances: Vec<Tracked>,
    keys: Vec<(u64, u32)>,
    layers: Vec<Layer>,
    /// The frame counter: a layer not drawn the frame before missed that
    /// frame's invalidations and is drawn afresh.
    frame: u64,
    /// The static casters' spheres that changed this frame (where they
    /// were and where they are): a layer they reach draws its static
    /// casters again.
    dirty: Vec<(Vec3, f32)>,
    /// Those that only turned to another level of detail.
    turned: Vec<(Vec3, f32)>,
    /// What left the cached casters this frame and what joined them, until
    /// they are told apart ([`ShadowCache::sort_changes`]).
    gone: Vec<Part>,
    come: Vec<Part>,
    /// Those of the terrains' parts and the still covers' chunks
    /// ([`ShadowCache::terrain`]): only a layer that draws them takes them.
    parts_dirty: Vec<(Vec3, f32)>,
    parts_turned: Vec<(Vec3, f32)>,
    /// Whether every layer catches up in this frame: a capture shows what
    /// is drawn now.
    pub at_once: bool,
    /// The drawn clock (s) the foliage sways by.
    pub clock: f64,
    /// The last frame a layer caught up in.
    caught_up: u64,
    /// Whether the frame's split draws any static caster.
    any_static: bool,
    /// A frame was planned and not submitted ([`ShadowCache::submitted`]):
    /// its layers were never drawn, so the next frame forgets them.
    pending: bool,
    /// The last split, when every instance it drew had stood still
    /// [`QUIET_FRAMES`] frames.
    settled: Option<Settled>,
    /// The terrains' shadow parts as last seen ([`ShadowCache::terrain`]),
    /// sorted by their hash.
    terrain: Vec<Part>,
    /// Last `(scene_id, structure_rev)` the incremental tracker was built at.
    last_structure: Option<(u64, u64)>,
    /// Last `sorted_revisions.update` seen by `split` (guards against skipped frames).
    last_update_serial: Option<u64>,
    last_batches: Vec<BatchInfo>,
    last_split: Split,
    batch_dynamic_counts: Vec<u32>,
    /// Sorted slots `k` whose `instances[submission[k]].quiet < QUIET_FRAMES`.
    unquiet: Vec<u32>,
    unquiet_scratch: Vec<u32>,
    merged_scratch: Vec<u32>,
    touched_batches_scratch: Vec<usize>,
}

/// Key identifying the exact inputs to [`ShadowCache::split`] on a settled frame.
pub(crate) type ShadowSplitKey = (u64, u64, u64, u64, u64, u64, bool);

/// A split whose every drawn instance had stood still [`QUIET_FRAMES`]
/// frames, so that standing still longer changes nothing of it, and what
/// it was split from.
#[derive(Debug)]
struct Settled {
    key: Option<ShadowSplitKey>,
    submitted: usize,
    batches: Vec<BatchInfo>,
    split: Split,
}

/// The hash the cache keys on (FNV-1a over 32-bit words).
pub(crate) fn hash_words(words: impl IntoIterator<Item = u32>) -> u64 {
    og_core::hash::hash_words(words.into_iter().map(u64::from))
}

/// The hash of an instance that casts no shadow.
pub(crate) const NO_SHADOW: u64 = 0;

/// What a sorted instance's shadow is drawn from, as [`ShadowCache::split`]
/// reads it: its GPU transform, sway, mesh and material, and the mesh's and
/// material's `revisions`, hashed; [`NO_SHADOW`] while it casts none.
pub(crate) fn instance_hash(
    t: &crate::instances::GpuTransform,
    inst: &crate::Instance,
    revisions: [u64; 2],
) -> u64 {
    if !crate::instances::casts(t.fx_packed) {
        return NO_SHADOW;
    }
    let (mesh, material) = (inst.mesh.index(), inst.material.index());
    hash_words(
        // shadow.wgsl reads look_layer and look_casts, not a hit flash,
        // tint, outline, sightlines or whether this caster receives shadows.
        bytemuck::cast_slice::<_, u32>(&t.columns)
            .iter()
            .copied()
            .chain([
                t.meta_bits & 0xffff,
                inst.sway.to_bits(),
                mesh as u32,
                material as u32,
            ])
            .chain(bytemuck::cast_slice::<_, u32>(&revisions).iter().copied()),
    )
}

/// Each sorted instance's [`instance_hash`], kept across frames: a frame
/// hashes again the instances [`crate::instances::Sorted::changed`] lists
/// and those whose mesh's or material's revision moved, and every one after
/// a fresh sort or an update it missed. Each hash is the one hashing them
/// all would give.
#[derive(Debug, Default)]
pub(crate) struct InstanceHashes {
    hashes: Vec<u64>,
    /// Per sorted instance, the hash it has at its finest level of detail
    /// ([`crate::RenderScene::set_mesh_levels`]).
    surfaces: Vec<u64>,
    /// Per sorted instance, the mesh and material its hash read.
    read: Vec<(u32, u32)>,
    /// Every mesh's and material's revision, as the hashes read them.
    meshes: Vec<u64>,
    materials: Vec<u64>,
    /// The update of the sorted instances the hashes are of.
    serial: Option<u64>,
    /// Monotonic revision bumped whenever any hash changes or is rebuilt.
    revision: u64,
    /// True if the last `update` performed a full rebuild or mesh/material sweep.
    full_rebuilt: bool,
}

/// Brings `kept` to `now`; per index whether it differed (a new index
/// did), `None` when none did.
fn moved(kept: &mut Vec<u64>, now: impl ExactSizeIterator<Item = u64>) -> Option<Vec<bool>> {
    let len = now.len();
    kept.truncate(len);
    let mut out: Option<Vec<bool>> = None;
    for (i, r) in now.enumerate() {
        match kept.get_mut(i) {
            Some(k) if *k == r => continue,
            Some(k) => *k = r,
            None => kept.push(r),
        }
        out.get_or_insert_with(|| vec![false; len])[i] = true;
    }
    out
}

impl InstanceHashes {
    pub(crate) fn hashes(&self) -> &[u64] {
        &self.hashes
    }

    /// Each instance's hash whichever level of detail the camera draws it
    /// at: what a map that does not follow the camera's levels is keyed on.
    pub(crate) fn surfaces(&self) -> &[u64] {
        &self.surfaces
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn full_rebuilt(&self) -> bool {
        self.full_rebuilt
    }

    /// The hashes of `n` sorted instances, from `sorted`'s update (its
    /// `serial` and `changed`): `hash(k)` is the k-th one's, the one at its
    /// finest level, and the mesh and material it read; `meshes` and `materials` give every mesh's
    /// and material's revision.
    pub(crate) fn update(
        &mut self,
        n: usize,
        (serial, changed): (u64, Option<&[u32]>),
        meshes: impl ExactSizeIterator<Item = u64>,
        materials: impl ExactSizeIterator<Item = u64>,
        mut hash: impl FnMut(usize) -> ([u64; 2], (u32, u32)),
    ) -> &[u64] {
        let mesh_moved = moved(&mut self.meshes, meshes);
        let material_moved = moved(&mut self.materials, materials);
        let follows = self.serial == Some(serial.wrapping_sub(1));
        self.serial = Some(serial);
        let mut any_changed = false;
        self.full_rebuilt = false;
        match changed.filter(|_| follows) {
            None => {
                self.full_rebuilt = true;
                any_changed = true;
                self.hashes.clear();
                self.surfaces.clear();
                self.read.clear();
                for k in 0..n {
                    let ([h, surface], r) = hash(k);
                    self.hashes.push(h);
                    self.surfaces.push(surface);
                    self.read.push(r);
                }
            }
            Some(changed) => {
                if self.hashes.len() != n {
                    self.hashes.resize(n, 0);
                    self.surfaces.resize(n, 0);
                    self.read.resize(n, (0, 0));
                    any_changed = true;
                }
                let mut put = |s: &mut Self, k: usize| {
                    let ([h, surface], r) = hash(k);
                    s.surfaces[k] = surface;
                    if s.hashes[k] != h || s.read[k] != r {
                        s.hashes[k] = h;
                        s.read[k] = r;
                        any_changed = true;
                    }
                };
                for &k in changed {
                    if (k as usize) < n {
                        put(self, k as usize);
                    }
                }
                if mesh_moved.is_some() || material_moved.is_some() {
                    self.full_rebuilt = true;
                    let stale = |(m, t): (u32, u32)| {
                        mesh_moved.as_ref().is_some_and(|v| v[m as usize])
                            || material_moved.as_ref().is_some_and(|v| v[t as usize])
                    };
                    for k in 0..n {
                        if stale(self.read[k]) {
                            put(self, k);
                        }
                    }
                }
            }
        }
        if any_changed {
            self.revision = self.revision.wrapping_add(1);
        }
        &self.hashes
    }
}

/// A layer's view: its shadow pass uniform's view and light (not its
/// clock: a material shader's batch is dynamic instead), the scene's
/// origin and the map's side.
pub(crate) fn view_key(view_proj: &[[f32; 4]; 4], light: [f32; 4], origin: Vec3, side: u32) -> u64 {
    hash_words(
        view_proj
            .iter()
            .flatten()
            .chain(&light)
            .chain(&origin.to_array())
            .map(|v| v.to_bits())
            .chain([side]),
    )
}

fn same_part(a: Option<Part>, b: Option<Part>) -> bool {
    let bits = |p: Option<Part>| {
        p.map(|p| {
            (
                p.hash,
                p.sphere.0.to_array().map(f32::to_bits),
                p.sphere.1.to_bits(),
            )
        })
    };
    bits(a) == bits(b)
}

impl Tracked {
    /// Another frame, its shadow drawn from `hash` and showing `surface`. One
    /// not seen before, or that casts from now or no longer, stands still
    /// until it moves; one that turns to another level does not move.
    fn see(&mut self, hash: u64, surface: u64) {
        self.quiet = if !self.seen || self.hash == NO_SHADOW || hash == NO_SHADOW {
            QUIET_FRAMES
        } else if self.surface != surface {
            0
        } else {
            self.quiet.saturating_add(1).min(QUIET_FRAMES)
        };
        self.hash = hash;
        self.surface = surface;
        self.seen = true;
    }

    /// Its place among the cached casters: `sphere` while its batch is one
    /// of them (`kept`) and it casts. What it was goes to `gone`, what it is
    /// to `come`.
    fn keep(
        &mut self,
        kept: bool,
        sphere: (Vec3, f32),
        (gone, come): (&mut Vec<Part>, &mut Vec<Part>),
    ) {
        let now = (kept && self.hash != NO_SHADOW).then_some(Part {
            hash: self.hash,
            surface: self.surface,
            sphere,
        });
        if !same_part(now, self.cached) {
            gone.extend(self.cached);
            come.extend(now);
            self.cached = now;
        }
    }
}

impl ShadowCache {
    /// Forgets every layer (the shadow arrays were made anew or resized);
    /// the instances keep their history.
    pub(crate) fn forget_layers(&mut self) {
        self.layers.clear();
    }

    /// Starts a frame: tracks each sorted instance (`submission[k]` its
    /// index in the scene's `submitted` instances, `hashes[k]` what its
    /// shadow is drawn from, `surfaces[k]` the same at its finest level,
    /// `spheres[k]` its world sphere) and splits the batches into static and
    /// dynamic.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn split(
        &mut self,
        key: ShadowSplitKey,
        update_serial: u64,
        hashes_full_rebuilt: bool,
        sorted_changed: Option<&[u32]>,
        (submitted, keys): (usize, &[(u64, u32)]),
        batches: &[BatchInfo],
        submission: &[u32],
        (hashes, surfaces): (&[u64], &[u64]),
        spheres: &[(Vec3, f32)],
    ) -> Split {
        self.frame += 1;
        self.dirty.clear();
        self.turned.clear();
        self.parts_dirty.clear();
        self.parts_turned.clear();
        if std::mem::replace(&mut self.pending, true) {
            self.layers.clear();
        }
        let same_order = self.keys == keys;
        if same_order
            && let Some(s) = &self.settled
            && s.key == Some(key)
            && s.submitted == submitted
            && s.batches == batches
        {
            self.any_static = s.split.any_static;
            self.last_update_serial = Some(update_serial);
            return s.split.clone();
        }
        self.settled = None;
        let structure_key = (key.0, key.1);
        // Incremental unsettled path: O(|changed| + |unquiet|) when the batch
        // layout and submission count did not change and no frame was skipped.
        if same_order
            && self.last_structure == Some(structure_key)
            && submitted == self.instances.len()
            && !hashes_full_rebuilt
            && self.last_batches == batches
            && let Some(changed) = sorted_changed
            && self.last_update_serial.is_some_and(|s| {
                s.wrapping_add(1) == update_serial || (s == update_serial && changed.is_empty())
            })
        {
            self.merged_scratch.clear();
            let (mut a, mut b) = (0usize, 0usize);
            while a < changed.len() || b < self.unquiet.len() {
                let next = match (changed.get(a), self.unquiet.get(b)) {
                    (Some(&x), Some(&y)) if x < y => {
                        a += 1;
                        x
                    }
                    (Some(&x), Some(&y)) if y < x => {
                        b += 1;
                        y
                    }
                    (Some(&x), Some(_)) => {
                        a += 1;
                        b += 1;
                        x
                    }
                    (Some(&x), None) => {
                        a += 1;
                        x
                    }
                    (None, Some(&y)) => {
                        b += 1;
                        y
                    }
                    (None, None) => break,
                };
                let ku = next as usize;
                if ku < submission.len() && submission[ku] != u32::MAX {
                    self.merged_scratch.push(next);
                }
            }
            self.unquiet_scratch.clear();
            self.touched_batches_scratch.clear();
            for &k_u32 in &self.merged_scratch {
                let k = k_u32 as usize;
                let bi = batches.partition_point(|b| b.first <= k_u32) - 1;
                let batch = &batches[bi];
                debug_assert!(k_u32 >= batch.first && k_u32 < batch.first + batch.count);
                let i = submission[k] as usize;
                let t = &mut self.instances[i];
                let was_dyn = t.quiet < QUIET_FRAMES;
                t.see(hashes[k], surfaces[k]);
                t.triangles = batch.triangles;
                t.sways = batch.sways;
                let is_dyn = t.quiet < QUIET_FRAMES;
                if was_dyn != is_dyn {
                    if is_dyn {
                        self.batch_dynamic_counts[bi] += 1;
                    } else {
                        self.batch_dynamic_counts[bi] -= 1;
                    }
                    if !self.touched_batches_scratch.contains(&bi) {
                        self.touched_batches_scratch.push(bi);
                    }
                }
                if is_dyn {
                    self.unquiet_scratch.push(k_u32);
                } else if !self.last_split.dynamic[bi] && batch.cast {
                    t.keep(true, spheres[k], (&mut self.gone, &mut self.come));
                }
            }
            let mut any_flipped = false;
            for &bi in &self.touched_batches_scratch {
                let batch = &batches[bi];
                let now_dyn = batch.always_dynamic || self.batch_dynamic_counts[bi] > 0;
                if now_dyn != self.last_split.dynamic[bi] {
                    self.last_split.dynamic[bi] = now_dyn;
                    any_flipped = true;
                    let slots = batch.first as usize..(batch.first + batch.count) as usize;
                    for k in slots {
                        let t = &mut self.instances[submission[k] as usize];
                        let to = (&mut self.gone, &mut self.come);
                        t.keep(batch.cast && !now_dyn, spheres[k], to);
                    }
                }
            }
            if any_flipped {
                self.last_split.any_static = batches
                    .iter()
                    .zip(&self.last_split.dynamic)
                    .any(|(b, &dyn_b)| b.cast && !dyn_b && b.count > 0);
            }
            // Rebuild `moving` in batch order (exact parity with the full path).
            let mut moving = Some(Vec::new());
            let mut u_idx = 0usize;
            for b in batches {
                let end = b.first + b.count;
                if !b.cast {
                    while u_idx < self.unquiet_scratch.len() && self.unquiet_scratch[u_idx] < end {
                        u_idx += 1;
                    }
                    continue;
                }
                if b.always_dynamic {
                    while u_idx < self.unquiet_scratch.len() && self.unquiet_scratch[u_idx] < end {
                        u_idx += 1;
                    }
                    for &sphere in &spheres[b.first as usize..end as usize] {
                        match &mut moving {
                            Some(m) if m.len() < MAX_TESTED_DYNAMIC => m.push(sphere),
                            _ => {
                                moving = None;
                                break;
                            }
                        }
                    }
                } else {
                    while u_idx < self.unquiet_scratch.len() && self.unquiet_scratch[u_idx] < end {
                        let k = self.unquiet_scratch[u_idx] as usize;
                        u_idx += 1;
                        match &mut moving {
                            Some(m) if m.len() < MAX_TESTED_DYNAMIC => m.push(spheres[k]),
                            _ => moving = None,
                        }
                    }
                }
                if moving.is_none() {
                    break;
                }
            }
            self.last_split.moving = moving;
            self.sort_changes();
            std::mem::swap(&mut self.unquiet, &mut self.unquiet_scratch);
            self.any_static = self.last_split.any_static;
            self.last_update_serial = Some(update_serial);
            if self.unquiet.is_empty() {
                self.settled = Some(Settled {
                    key: Some(key),
                    submitted,
                    batches: batches.to_vec(),
                    split: self.last_split.clone(),
                });
            }
            return self.last_split.clone();
        }
        self.follow(submitted, keys, submission, hashes, surfaces);
        if !same_order {
            self.keys.clear();
            self.keys.extend_from_slice(keys);
        }
        self.unquiet.clear();
        for (k, &i) in submission.iter().enumerate() {
            if i != u32::MAX && self.instances[i as usize].quiet < QUIET_FRAMES {
                self.unquiet.push(k as u32);
            }
        }
        let settled = self.unquiet.is_empty();
        let mut split = Split {
            dynamic: Vec::with_capacity(batches.len()),
            moving: Some(Vec::new()),
            ..Default::default()
        };
        self.batch_dynamic_counts.clear();
        self.batch_dynamic_counts.reserve(batches.len());
        for b in batches {
            let slots = b.first as usize..(b.first + b.count) as usize;
            let dyn_count = submission[slots.clone()]
                .iter()
                .filter(|&&i| self.instances[i as usize].quiet < QUIET_FRAMES)
                .count() as u32;
            self.batch_dynamic_counts.push(dyn_count);
            let dynamic = b.always_dynamic || dyn_count > 0;
            split.dynamic.push(dynamic);
            split.any_static |= b.cast && !dynamic && b.count > 0;
            for k in slots {
                let t = &mut self.instances[submission[k] as usize];
                t.triangles = b.triangles;
                t.sways = b.sways;
                let inst_dynamic = b.always_dynamic || t.quiet < QUIET_FRAMES;
                let to = (&mut self.gone, &mut self.come);
                t.keep(b.cast && !dynamic, spheres[k], to);
                // Only truly moving instances enter `split.moving`, so one
                // moving rigid body in a 500-instance batch does not overflow
                // `MAX_TESTED_DYNAMIC` or force dynamic overlays in unrelated
                // cascades and local lights.
                if b.cast && inst_dynamic {
                    match &mut split.moving {
                        Some(m) if m.len() < MAX_TESTED_DYNAMIC => m.push(spheres[k]),
                        _ => split.moving = None,
                    }
                }
            }
        }
        self.sort_changes();
        self.any_static = split.any_static;
        self.last_structure = Some(structure_key);
        self.last_update_serial = Some(update_serial);
        self.last_batches.clear();
        self.last_batches.extend_from_slice(batches);
        self.last_split = split.clone();
        if settled {
            self.settled = Some(Settled {
                key: Some(key),
                submitted,
                batches: batches.to_vec(),
                split: split.clone(),
            });
        }
        split
    }

    /// Follow a moving part even when both its transform and its slot change.
    /// A fade submits two levels under one name; follow the one casting the
    /// shadow. Unnamed submissions still match by shadow, surface, then slot.
    fn follow(
        &mut self,
        submitted: usize,
        keys: &[(u64, u32)],
        submission: &[u32],
        hashes: &[u64],
        surfaces: &[u64],
    ) {
        let mut old = std::mem::replace(&mut self.instances, vec![Tracked::default(); submitted]);
        let mut new: Vec<([u64; 2], u32)> = Vec::new();
        for ((&i, &hash), &surface) in submission.iter().zip(hashes).zip(surfaces) {
            if i == u32::MAX {
                continue;
            }
            let slot = i as usize;
            match old.get_mut(slot) {
                Some(t)
                    if t.seen
                        && keys.get(slot) == self.keys.get(slot)
                        && (t.hash == hash
                            || (slot < keys.len() && t.hash != NO_SHADOW && hash != NO_SHADOW)) =>
                {
                    self.instances[i as usize] = std::mem::take(t);
                    self.instances[i as usize].see(hash, surface);
                }
                _ => new.push(([hash, surface], i)),
            }
        }
        if !new.is_empty() && !keys.is_empty() && !self.keys.is_empty() {
            let mut displaced = rustc_hash::FxHashMap::default();
            for (i, (&key, t)) in self.keys.iter().zip(&old).enumerate() {
                if t.seen && t.hash != NO_SHADOW {
                    displaced.insert(key, i);
                }
            }
            new.retain(|&([hash, surface], i)| {
                if hash != NO_SHADOW
                    && let Some(from) = keys.get(i as usize).and_then(|k| displaced.remove(k))
                {
                    let t = &mut self.instances[i as usize];
                    *t = std::mem::take(&mut old[from]);
                    t.see(hash, surface);
                    return false;
                }
                true
            });
        }
        // By what the shadow is drawn from, then by the surface alone.
        for by in 0..2 {
            if new.is_empty() {
                break;
            }
            new.sort_unstable_by_key(|n| (n.0[by], n.1));
            let mut left: Vec<(u64, u32)> = (0u32..)
                .zip(&old)
                .filter(|(_, t)| t.seen)
                .map(|(i, t)| ([t.hash, t.surface][by], i))
                .collect();
            left.sort_unstable();
            let mut at = 0;
            new.retain(|&(name, i)| {
                while left.get(at).is_some_and(|l| l.0 < name[by]) {
                    at += 1;
                }
                let Some(&(_, from)) = left.get(at).filter(|l| l.0 == name[by]) else {
                    return true;
                };
                at += 1;
                self.instances[i as usize] = std::mem::take(&mut old[from as usize]);
                self.instances[i as usize].see(name[0], name[1]);
                false
            });
        }
        if !new.is_empty() {
            for ([hash, surface], i) in new {
                let t = &mut self.instances[i as usize];
                if i as usize >= keys.len()
                    && let Some(previous) = old.get_mut(i as usize)
                {
                    *t = std::mem::take(previous);
                }
                t.see(hash, surface);
            }
        }
        self.gone.extend(old.iter().filter_map(|t| t.cached));
    }

    /// Tells the casters that turned to another level of detail, one level
    /// gone and another of the same surface come, from those that changed.
    fn sort_changes(&mut self) {
        let (gone, come) = (&mut self.gone, &mut self.come);
        gone.sort_by_key(|p| p.surface);
        come.sort_by_key(|p| p.surface);
        let (mut a, mut b) = (0, 0);
        while a < gone.len() || b < come.len() {
            match (gone.get(a), come.get(b)) {
                (Some(g), Some(c)) if g.surface == c.surface => {
                    let to = if g.hash == c.hash {
                        &mut self.dirty
                    } else {
                        &mut self.turned
                    };
                    to.extend([g.sphere, c.sphere]);
                    (a, b) = (a + 1, b + 1);
                }
                (Some(g), c) if c.is_none_or(|c| g.surface < c.surface) => {
                    self.dirty.push(g.sphere);
                    a += 1;
                }
                (_, Some(c)) => {
                    self.dirty.push(c.sphere);
                    b += 1;
                }
                (_, None) => unreachable!("one list is left"),
            }
        }
        gone.clear();
        come.clear();
    }

    /// Brings the terrains' shadow parts to this frame's: a part that
    /// changed, came or went invalidates the layers its old or new sphere
    /// reaches, and leaves them behind where its surface was drawn before
    /// and still is. Between [`ShadowCache::split`] and the frame's plans.
    pub(crate) fn terrain(&mut self, mut parts: Vec<Part>) {
        parts.sort_unstable_by_key(|p| p.hash);
        let (mut a, mut b) = (0, 0);
        let (old, new) = (&self.terrain, &parts);
        let mut changed: Vec<&Part> = Vec::new();
        while a < old.len() || b < new.len() {
            match (old.get(a), new.get(b)) {
                (Some(o), Some(n)) if o.hash == n.hash => {
                    a += 1;
                    b += 1;
                }
                (Some(o), n) if n.is_none_or(|n| o.hash < n.hash) => {
                    changed.push(o);
                    a += 1;
                }
                (_, Some(n)) => {
                    changed.push(n);
                    b += 1;
                }
                (_, None) => unreachable!("one list is left"),
            }
        }
        if !changed.is_empty() {
            let surfaces = |parts: &[Part]| -> std::collections::HashSet<u64> {
                parts.iter().map(|p| p.surface).collect()
            };
            let (was, is) = (surfaces(old), surfaces(new));
            for p in changed {
                if was.contains(&p.surface) && is.contains(&p.surface) {
                    self.parts_turned.push(p.sphere);
                } else {
                    self.parts_dirty.push(p.sphere);
                }
            }
        }
        self.terrain = parts;
    }

    /// The sorted slots of the instances that moved within the last
    /// [`QUIET_FRAMES`] frames, as of the last split.
    pub(crate) fn unquiet(&self) -> &[u32] {
        &self.unquiet
    }

    /// The frame's plans were encoded and submitted: its layers hold what
    /// they say.
    pub(crate) fn submitted(&mut self) {
        self.pending = false;
    }

    /// Whether a layer of `frustum` needs its dynamic casters drawn over
    /// it, as far as the split's instances go (the renderer adds the
    /// casters it draws unculled).
    pub(crate) fn moving_in(split: &Split, frustum: &Frustum) -> bool {
        match &split.moving {
            Some(m) => m.iter().any(|&(c, r)| frustum.intersects_sphere(c, r)),
            None => true,
        }
    }

    /// If a local shadow light shifted its layer index (because another light
    /// turned on/off or reordered), finds the previous slot `>= min_slot` that
    /// already cached `key`, swaps its metadata into `slot`, and returns the
    /// old slot index so the caller can swap the matching `KeptLayer` GPU
    /// texture in O(1) without re-rasterizing static casters.
    pub(crate) fn adopt_local_slot(
        &mut self,
        slot: usize,
        min_slot: usize,
        key: u64,
    ) -> Option<usize> {
        if self.layers.len() <= slot {
            self.layers.resize(slot + 1, Layer::default());
        }
        if self.layers[slot].key == Some(key) {
            return None;
        }
        let frame = self.frame;
        let other = (min_slot..self.layers.len()).find(|&i| {
            i != slot
                && self.layers[i].key == Some(key)
                && self.layers[i].frame + 1 == frame
                && self.layers[i].cached
        })?;
        self.layers.swap(slot, other);
        // Live array layer `slot` previously held another light's pixels, so
        // force restore from the swapped `KeptLayer` rather than skipping draw.
        self.layers[slot].live_pure = false;
        Some(other)
    }

    /// What shadow `slot` does this frame: drawn from view `key` over
    /// `frustum` into `texels` texels, with dynamic casters to draw over
    /// it (`overlay`) or not, and the terrains' parts and the still covers'
    /// chunks among its static casters (`parts`) or not (the far static
    /// view). `extra_static_triangles` accounts for static terrain and
    /// clustered meshlet casters cached alongside static batches. `swaying`:
    /// what it does with the foliage that sways in it. Call
    /// [`ShadowCache::split`] and [`ShadowCache::terrain`] first.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn plan(
        &mut self,
        slot: usize,
        key: u64,
        frustum: &Frustum,
        overlay: bool,
        defer_overlay: bool,
        parts: bool,
        texels: u64,
        extra_static_triangles: u64,
        swaying: Swaying,
    ) -> Plan {
        if self.layers.len() <= slot {
            self.layers.resize(slot + 1, Layer::default());
        }
        let (frame, clock) = (self.frame, self.clock);
        let s = &mut self.layers[slot];
        // (Foliage a wind sets moving or leaves at rest comes or goes.)
        let same_key = s.frame + 1 == frame
            && s.key == Some(key)
            && std::mem::discriminant(&s.swaying) == std::mem::discriminant(&swaying);
        s.swaying = swaying;
        // A view that held until now is likely to hold again: a cascade's
        // moves in steps (`shadow_fit.rs`).
        let holds = same_key || s.still;
        s.still = same_key;
        let reached = |&(c, r): &(Vec3, f32)| frustum.intersects_sphere(c, r);
        if self.turned.iter().any(reached) || (parts && self.parts_turned.iter().any(reached)) {
            s.behind = Some((s.behind.map_or(frame, |b| b.0), frame));
        }
        // One layer a frame, so that they do not all draw in the same one.
        let turn = self.caught_up != frame;
        let catches_up = s.behind.is_some_and(|(first, last)| {
            self.at_once
                || (turn
                    && (frame - last >= u64::from(QUIET_FRAMES) || frame - first >= BEHIND_FRAMES))
        }) || match swaying {
            // (A clock set back counts as well.)
            Swaying::Kept(hold) => {
                let swung = (clock - s.drawn).abs();
                (self.at_once && swung > 0.0) || (turn && swung >= hold)
            }
            Swaying::None | Swaying::Over => false,
        };
        let clean = same_key
            && !catches_up
            && !self.dirty.iter().any(reached)
            && !(parts && self.parts_dirty.iter().any(reached));
        if !clean {
            s.behind = None;
            if same_key && catches_up {
                self.caught_up = frame;
            }
        }
        // A sliced cascade keeps its live composite between turns. Do not
        // defer the first overlay, a changed view, or a static invalidation.
        if defer_overlay && overlay && clean && !s.live_pure {
            s.frame = frame;
            return Plan::default();
        }
        let kept = clean && (s.live_pure || s.cached);
        s.key = Some(key);
        s.frame = frame;
        if !clean {
            s.worth = None;
        }
        if !kept {
            s.cached = false;
            s.drawn = clock;
        }
        if !overlay {
            // Static casters alone: the live layer holds them.
            let plan = Plan {
                draw_static: !kept,
                restore: kept && !s.live_pure,
                ..Plan::default()
            };
            s.live_pure = true;
            return plan;
        }
        // A view that moves on every frame has nothing to keep yet; one
        // that holds keeps what costs more to draw than to put back.
        let instances = &self.instances;
        let has_static = self.any_static || extra_static_triangles > 0;
        let worth = has_static
            && holds
            && *s.worth.get_or_insert_with(|| {
                let kept = |t: &Tracked| !t.sways || swaying != Swaying::Over;
                worth_keeping(instances, kept, frustum, texels, extra_static_triangles)
            });
        if !worth {
            s.cached = false;
            s.live_pure = false;
            return Plan::ALL;
        }
        // Kept from now (a still view whose static casters changed, one
        // that took a step, a layer that held them alone), or put back.
        let plan = Plan {
            draw_static: !kept,
            save: !s.cached,
            restore: s.cached,
            overlay: true,
        };
        s.cached = true;
        s.live_pure = false;
        plan
    }
}

/// Whether the static casters (`kept`) that reach `frustum` cost more to draw than
/// a layer of `texels` costs to put back.
fn worth_keeping(
    instances: &[Tracked],
    kept: impl Fn(&Tracked) -> bool,
    frustum: &Frustum,
    texels: u64,
    extra_static_triangles: u64,
) -> bool {
    let need = (texels / KEEP_TEXELS_PER_TRIANGLE).max(1);
    let mut triangles = extra_static_triangles;
    if triangles >= need {
        return true;
    }
    instances.iter().filter(|t| kept(t)).any(|t| {
        if let Some((c, r)) = t.cached.map(|p| p.sphere)
            && frustum.intersects_sphere(c, r)
        {
            triangles += u64::from(t.triangles);
        }
        triangles >= need
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moving_part_keeps_its_overlay_when_its_submission_index_changes() {
        let mut cache = ShadowCache::default();
        let mut frame = |tick, inserted: bool| {
            // A non-caster appears before the car, then leaves. The building stays.
            let start = usize::from(!inserted);
            let hashes = &[NO_SHADOW, 100 + tick, 20][start..];
            let batches: Vec<_> = (0..hashes.len() as u32)
                .map(|first| BatchInfo {
                    first,
                    count: 1,
                    cast: hashes[first as usize] != NO_SHADOW,
                    triangles: 1000,
                    always_dynamic: false,
                    sways: false,
                })
                .collect();
            let split = cache.split(
                (1, tick, tick, 1, 1, tick, false),
                tick,
                true,
                None,
                (hashes.len(), &[(1, 0), (2, 3), (2, 4)][start..]),
                &batches,
                &[0, 1, 2][..hashes.len()],
                (hashes, hashes),
                &[(Vec3::ZERO, 1.0); 3][start..],
            );
            let plan = cache.plan(
                0,
                1,
                &Frustum(Vec::new()),
                split.dynamic.contains(&true),
                false,
                true,
                1,
                0,
                Swaying::None,
            );
            cache.submitted();
            (plan.draw_static, plan.overlay)
        };
        assert_eq!(frame(1, false), (true, false));
        assert_eq!(frame(2, false), (true, true));
        assert_eq!(frame(3, false), (false, true));
        assert_eq!(frame(4, true), (false, true));
        assert_eq!(frame(5, false), (false, true));
    }

    #[test]
    fn incremental_shadow_split_matches_full_path_through_move_and_settle() {
        let batches = vec![
            BatchInfo {
                first: 0,
                count: 2,
                cast: true,
                triangles: 100,
                always_dynamic: false,
                sways: false,
            },
            BatchInfo {
                first: 2,
                count: 2,
                cast: true,
                triangles: 100,
                always_dynamic: false,
                sways: false,
            },
        ];
        let submission = vec![0u32, 1, 2, 3];
        let mut hashes = vec![10u64, 20, 30, 40];
        let mut spheres = vec![
            (Vec3::new(0.0, 0.0, 0.0), 1.0),
            (Vec3::new(2.0, 0.0, 0.0), 1.0),
            (Vec3::new(4.0, 0.0, 0.0), 1.0),
            (Vec3::new(6.0, 0.0, 0.0), 1.0),
        ];
        let mut inc = ShadowCache::default();
        let mut full = ShadowCache::default();

        #[allow(clippy::too_many_arguments)]
        fn step(
            inc: &mut ShadowCache,
            full: &mut ShadowCache,
            frame_key: ShadowSplitKey,
            update_serial: u64,
            changed: Option<&[u32]>,
            batches: &[BatchInfo],
            submission: &[u32],
            hashes: &[u64],
            spheres: &[(Vec3, f32)],
        ) -> Split {
            let a = inc.split(
                frame_key,
                update_serial,
                false,
                changed,
                (4, &[]),
                batches,
                submission,
                (hashes, hashes),
                spheres,
            );
            inc.submitted();
            // Force full path on reference cache via `hashes_full_rebuilt = true` and `None`.
            let b = full.split(
                (
                    frame_key.0,
                    frame_key.1 + 999,
                    frame_key.2,
                    frame_key.3,
                    frame_key.4,
                    frame_key.5,
                    frame_key.6,
                ),
                update_serial,
                true,
                None,
                (4, &[]),
                batches,
                submission,
                (hashes, hashes),
                spheres,
            );
            full.submitted();
            assert_eq!(a.dynamic, b.dynamic);
            assert_eq!(a.any_static, b.any_static);
            assert_eq!(a.moving, b.moving);
            assert_eq!(inc.dirty, full.dirty);
            a
        }

        // Frame 1: initial settle.
        let s1 = step(
            &mut inc,
            &mut full,
            (1, 1, 1, 1, 1, 1, false),
            1,
            None,
            &batches,
            &submission,
            &hashes,
            &spheres,
        );
        assert_eq!(s1.dynamic, vec![false, false]);
        assert!(inc.settled.is_some());

        // Frame 2: steady O(1) settled hit.
        let s2 = step(
            &mut inc,
            &mut full,
            (1, 1, 1, 1, 1, 1, false),
            2,
            Some(&[]),
            &batches,
            &submission,
            &hashes,
            &spheres,
        );
        assert_eq!(s2.dynamic, vec![false, false]);
        assert!(inc.dirty.is_empty());

        // Frame 3: slot 2 moves -> batch 1 becomes dynamic, batch 0 stays static.
        hashes[2] = 31;
        spheres[2] = (Vec3::new(5.0, 0.0, 0.0), 1.0);
        let s3 = step(
            &mut inc,
            &mut full,
            (1, 1, 2, 1, 2, 2, false),
            3,
            Some(&[2]),
            &batches,
            &submission,
            &hashes,
            &spheres,
        );
        assert_eq!(s3.dynamic, vec![false, true]);
        assert_eq!(s3.moving.as_ref().unwrap().len(), 1);
        assert!(inc.settled.is_none());

        // Frames 4..4+QUIET_FRAMES: slot 2 stands still until it re-settles.
        let mut serial = 3u64;
        for f in 0..QUIET_FRAMES {
            serial += 1;
            let s = step(
                &mut inc,
                &mut full,
                (1, 1, 2, 1, 2, 2, false),
                serial,
                Some(&[]),
                &batches,
                &submission,
                &hashes,
                &spheres,
            );
            if f + 1 < QUIET_FRAMES {
                assert_eq!(s.dynamic, vec![false, true]);
                assert!(inc.settled.is_none());
            } else {
                assert_eq!(s.dynamic, vec![false, false]);
                assert!(inc.settled.is_some());
            }
        }

        // Skipped serial (+2) after moving slot 0 falls back cleanly to the full path.
        hashes[0] = 11;
        spheres[0] = (Vec3::new(1.0, 0.0, 0.0), 1.0);
        let s_skip = step(
            &mut inc,
            &mut full,
            (1, 1, 3, 1, 3, 3, false),
            serial + 2,
            Some(&[]),
            &batches,
            &submission,
            &hashes,
            &spheres,
        );
        assert_eq!(s_skip.dynamic, vec![true, false]);
        assert!(inc.settled.is_none());
    }

    /// A level that joins and leaves the submission ahead of others, as a
    /// cross-fade's does, moves none of them; the pair's shadow changes
    /// hands once, and that leaves the layers behind.
    #[test]
    fn a_cross_fade_moves_nothing_and_turns_once() {
        // The casters by name: a rock, a tree's two levels, a stone.
        let (rock, near, far, stone) = (10u64, 20, 21, 30);
        let sphere = |x: f32| (Vec3::new(x, 0.0, 0.0), 1.0);
        let mut cache = ShadowCache::default();
        let mut serial = 0;
        let mut frame = |drawn: &[(u64, f32)]| {
            serial += 1;
            let batches: Vec<BatchInfo> = (0..drawn.len() as u32)
                .map(|first| BatchInfo {
                    first,
                    count: 1,
                    cast: true,
                    triangles: 100,
                    always_dynamic: false,
                    sways: false,
                })
                .collect();
            let submission: Vec<u32> = (0..drawn.len() as u32).collect();
            let hashes: Vec<u64> = drawn.iter().map(|d| d.0).collect();
            // The tree's surface is its near level's.
            let surfaces: Vec<u64> = (hashes.iter())
                .map(|&h| if h == far { near } else { h })
                .collect();
            let spheres: Vec<_> = drawn.iter().map(|d| sphere(d.1)).collect();
            let split = cache.split(
                (1, serial, serial, 1, 1, serial, false),
                serial,
                true,
                None,
                (drawn.len(), &[]),
                &batches,
                &submission,
                (&hashes, &surfaces),
                &spheres,
            );
            cache.submitted();
            let changed = (cache.dirty.clone(), cache.turned.clone());
            (split.dynamic.contains(&true), changed)
        };
        let still = (false, (vec![], vec![]));
        frame(&[(rock, 0.0), (near, 5.0), (stone, 9.0)]);
        // The far level comes in ahead of all, casting nothing yet.
        let pair = |a, b| [(b, 5.0), (rock, 0.0), (a, 5.0), (stone, 9.0)];
        assert_eq!(frame(&pair(near, NO_SHADOW)), still);
        assert_eq!(frame(&pair(near, NO_SHADOW)), still);
        // The middle: the one stops, the other starts.
        let hands = frame(&pair(NO_SHADOW, far));
        assert_eq!(hands, (false, (vec![], vec![sphere(5.0); 2])));
        assert_eq!(frame(&pair(NO_SHADOW, far)), still);
        // The near level goes.
        assert_eq!(frame(&[(far, 5.0), (rock, 0.0), (stone, 9.0)]), still);
        // Nor does a level that turns at once, wherever it was.
        let at_once = frame(&[(rock, 0.0), (near, 5.0), (stone, 9.0)]);
        assert_eq!(at_once, hands);
        // What does move is dynamic.
        assert!(frame(&[(11, 1.0), (near, 5.0), (stone, 9.0)]).0);
    }

    /// The levels of a terrain that slide along with the camera are drawn
    /// again once they rest or after a while, one layer a frame; an edit, a
    /// view that moved and a capture do not wait.
    #[test]
    fn levels_that_slide_leave_a_layer_behind_for_a_while() {
        let everything = Frustum(Vec::new());
        let mut cache = ShadowCache::default();
        let mut serial = 0;
        // Which of two layers a frame draws.
        let mut frame = |ground: u64, slid: u64, view: u64, at_once: bool| {
            serial += 1;
            cache.at_once = at_once;
            let key = (1, 1, 1, 1, 1, 1, false);
            cache.split(
                key,
                serial,
                false,
                None,
                (0, &[]),
                &[],
                &[],
                (&[], &[]),
                &[],
            );
            let level = |k: u64| Part {
                hash: hash_words([
                    ground as u32,
                    k as u32,
                    if k == 0 { slid as u32 } else { 0 },
                ]),
                surface: ground,
                sphere: (Vec3::ZERO, 1.0),
            };
            cache.terrain(vec![level(0), level(1)]);
            let drawn = [0, 1].map(|slot| {
                let plan = cache.plan(
                    slot,
                    view,
                    &everything,
                    false,
                    false,
                    true,
                    1,
                    0,
                    Swaying::None,
                );
                plan.draw_static
            });
            cache.submitted();
            drawn
        };
        assert_eq!(frame(7, 0, 1, false), [true; 2]);
        // It slides on every frame: each layer once in `BEHIND_FRAMES`.
        let mut count = [0; 2];
        for slid in 1..=3 * BEHIND_FRAMES {
            let drawn = frame(7, slid, 1, false);
            assert_ne!(drawn, [true; 2], "both in frame {slid}");
            count = [0, 1].map(|i| count[i] + u64::from(drawn[i]));
        }
        assert!(count.iter().all(|n| (2..=3).contains(n)), "{count:?}");
        // It comes to rest: once more each, and then never.
        assert_eq!(frame(7, 999, 1, true), [true; 2]);
        let rest: Vec<_> = (0..40).map(|_| frame(7, 1000, 1, false)).collect();
        let last = rest.iter().rposition(|d| d[0] || d[1]).unwrap();
        assert_eq!(last, usize::from(QUIET_FRAMES) + 1);
        assert!(rest.iter().all(|d| *d != [true; 2]));
        // A view that moved, a capture and an edit are drawn there and then.
        assert_eq!(frame(7, 1001, 2, false), [true; 2]);
        assert_eq!(frame(7, 1002, 2, false), [false; 2]);
        assert_eq!(frame(7, 1002, 2, true), [true; 2]);
        assert_eq!(frame(8, 1002, 2, false), [true; 2]);
        assert_eq!(frame(8, 1002, 2, false), [false; 2]);
    }

    /// Foliage a breeze moves is drawn over a fine layer in every frame, stays
    /// among what a coarse one keeps until its sway shows there, and for good
    /// where it never does; a capture shows it as it stands.
    #[test]
    fn a_coarse_layer_keeps_foliage_a_breeze_moves() {
        let (tree, lean) = (12.0, 0.4);
        assert_eq!(sway_hold(0.01, tree, lean), None);
        assert_eq!(sway_hold(1.0, tree, lean), Some(f64::INFINITY));
        let hold = sway_hold(0.1, tree, lean).unwrap();
        // A gale shows sooner.
        assert!(sway_hold(0.1, tree, 2.0 * lean).unwrap() < hold);

        let everything = Frustum(Vec::new());
        // A tree and a rock.
        let grove = [true, false].map(|sways| BatchInfo {
            first: u32::from(!sways),
            count: 1,
            cast: true,
            triangles: 1000,
            always_dynamic: false,
            sways,
        });
        let mut cache = ShadowCache::default();
        let mut serial = 0;
        let mut frame = |clock: f64, swaying: Swaying, at_once: bool| {
            serial += 1;
            (cache.clock, cache.at_once) = (clock, at_once);
            let key = (1, 1, 1, 1, 1, 1, false);
            let spheres = [(Vec3::ZERO, 6.0); 2];
            let split = cache.split(
                key,
                serial,
                false,
                Some(&[]),
                (2, &[]),
                &grove,
                &[0, 1],
                (&[5, 6], &[5, 6]),
                &spheres,
            );
            assert_eq!(split.dynamic, [false; 2]);
            // Someone walks through it: something is drawn over it each frame.
            let plan = cache.plan(0, 1, &everything, true, false, true, 1, 0, swaying);
            cache.submitted();
            plan.draw_static
        };
        let keeps = Swaying::Kept(hold);
        frame(0.0, keeps, false);
        frame(0.0, keeps, false);
        assert!(!frame(0.9 * hold, keeps, false));
        assert!(frame(1.1 * hold, keeps, false));
        assert!(!frame(1.2 * hold, keeps, false));
        assert!(frame(1.2 * hold + 0.01, keeps, true));
        assert!(!frame(1e3, Swaying::Kept(f64::INFINITY), false));
        // The wind sets it moving over the layer, then drops: out of what the
        // layer keeps, and back in.
        for turned in [Swaying::Over, Swaying::None] {
            assert!(frame(1e3, turned, false));
            assert!(!frame(1e3, turned, false));
        }
    }
}
