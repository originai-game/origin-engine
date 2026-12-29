//! The last frame's models, kept (`frame/models.rs`): an og.Model row
//! whose inputs are the last frame's, under the same view, draws what it
//! drew then, copied, instead of being built again (its level picked, its
//! parts walked, its meshes asked whether the cluster path draws them).
//! So a frame where little moves builds only what moved.
//!
//! A row is copied when, bit for bit, its entity, model, look (so not
//! while it fades in), bias,
//! sway, the parts it draws from and its drawn world matrix are the last
//! frame's, it is replaced by a proxy or not as then, its level and
//! every part's were settled (the hysteresis kept the levels it found)
//! and it was neither posed nor a crowd. The view is everything else the rows are built
//! from: the camera, the view's height, the settings' bias, the level
//! view, baked lighting and the cluster path, with the counts of the
//! changes to the meshes, materials, lightmaps and HLOD places; a model
//! loaded or reloaded forgets the whole list ([`KeptModels::forget`]).
//! The HLOD proxies are copied when every row and the HLOD places are
//! as they were and its last walk changed no choice.
//!
//! Each frame's list is numbered, and a frame that copied every model
//! promises the renderer that its models' instances are the last list's
//! (`og_render::KeptInstances`, [`KeptModels::promise`]), so the renderer
//! does not compare them again.

use super::*;
use crate::present::hlod::PlaceIn;

/// Camera parameters that affect LOD distance selection (excludes rotation/target/up/exposure).
#[derive(Clone, Copy, PartialEq)]
struct CameraLod {
    position: [u32; 3],
    projection: og_render::Projection,
}

/// View state that never changes with camera motion alone.
#[derive(Clone, Copy, PartialEq)]
struct StaticView {
    projection: og_render::Projection,
    view_height: u32,
    bias: u32,
    debug: bool,
    baked: bool,
    meshlets: bool,
    meshlet_serial: u64,
    lightmaps: u64,
    hlod_changes: u64,
}

/// What the rows of a frame's models are built from besides their own
/// inputs.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct ModelsView {
    static_view: StaticView,
    camera_lod: CameraLod,
}

impl ModelsView {
    pub(crate) fn of(
        rs: &RenderState,
        view_height: f32,
        bias: f32,
        debug: bool,
        baked: bool,
    ) -> Self {
        let cam = &rs.scene.frame.camera;
        let projection = cam.projection;
        ModelsView {
            static_view: StaticView {
                projection,
                view_height: view_height.to_bits(),
                bias: bias.to_bits(),
                debug,
                baked,
                meshlets: rs.scene.objects.meshlets,
                meshlet_serial: rs.scene.meshlet_serial(),
                lightmaps: rs.baked.serial,
                hlod_changes: rs.hlod.changes,
            },
            camera_lod: CameraLod {
                position: cam.position.to_array().map(f32::to_bits),
                projection,
            },
        }
    }
}

/// One og.Model row's inputs, compared bit for bit.
#[derive(Clone, Copy)]
pub(crate) struct RowIn {
    pub entity: u64,
    pub asset: u64,
    /// The parts it draws from (its lightmap's or its model's), by
    /// address: the same while the view's counts hold.
    pub source: usize,
    pub variant: u64,
    pub look: crate::present::fx::ModelLook,
    /// og.Model.seam: what the look's seam is made by (`crate::present::seam`).
    pub seam: crate::host::wire::SeamMode,
    pub bias: f32,
    pub sway: f32,
    pub matrix: Mat4,
    pub posed: bool,
    pub crowd: bool,
    /// What the weather left on it is its own (og.Weathered): it draws off
    /// the cluster path, at its level's mesh.
    pub worn: bool,
    pub is_static: bool,
}

impl RowIn {
    fn same(&self, o: &RowIn) -> bool {
        let look = |r: &RowIn| {
            let f = &r.look.fx;
            let c = |v: Vec3| v.to_array().map(f32::to_bits);
            (
                [f.flash.to_bits(), r.bias.to_bits(), r.sway.to_bits()],
                c(f.flash_color),
                c(f.tint),
                (
                    (f.outline, f.lit),
                    (r.look.cast, r.look.receive, r.look.hair),
                    f.reveal.to_bits(),
                    f.seam,
                    f.join,
                ),
            )
        };
        let m = |r: &RowIn| r.matrix.to_cols_array().map(f32::to_bits);
        (self.entity, self.asset, self.source, self.variant)
            == (o.entity, o.asset, o.source, o.variant)
            && (self.posed, self.crowd, self.worn, self.is_static)
                == (o.posed, o.crowd, o.worn, o.is_static)
            && look(self) == look(o)
            && m(self) == m(o)
    }
}

/// Where a row's output starts in a frame's lists.
#[derive(Clone, Copy, Default)]
struct At {
    instances: usize,
    keys: usize,
    impostors: usize,
}

/// How a row was drawn.
#[derive(Clone, Copy)]
struct Drew {
    replaced: bool,
    /// The level it drew (the next frame's hysteresis).
    level: u8,
    /// Whether the asset has multiple LODs (position-dependent).
    has_lod: bool,
    /// Whether the next frame may copy it: settled, not posed, no crowd.
    copyable: bool,
}

/// One frame's models: their inputs, and what they drew when `stored`.
#[derive(Default)]
struct Frame {
    /// None: nothing to compare with (forgotten, or never built).
    view: Option<ModelsView>,
    /// Whether the lists below hold the frame's output.
    stored: bool,
    rows: Vec<RowIn>,
    drew: Vec<Drew>,
    /// Per row where its output starts, then where the last ends.
    at: Vec<At>,
    /// The HLOD's inputs ([`crate::present::hlod::inputs`]) and where its
    /// proxies start and end.
    hlod: Option<(Vec<PlaceIn>, At, At)>,
    instances: Vec<og_render::Instance>,
    keys: Vec<(u64, u32)>,
    /// Per instance its level for the cluster path, `u8::MAX` for none.
    levels: Vec<u8>,
    /// Where the models' instances start in the frame's list (after a
    /// fractured model's chunks).
    start: usize,
    impostors: Vec<og_render::ImpostorDraw>,
}

/// The last frame's models, and the lists the next frame is built in.
#[derive(Default)]
pub(crate) struct KeptModels {
    last: Frame,
    next: Frame,
    /// Rows the last frame copied, and whether it copied its proxies.
    pub(crate) copied: usize,
    pub(crate) copied_hlod: bool,
    /// The number of the last frame's list (one more each frame).
    pub(crate) list: u64,
    /// The last frame's promise: the list before it, and how many of its
    /// first instances this one repeats (every model copied, none before).
    repeats: Option<(u64, usize)>,
    /// The render origin the last list was moved to, as bits.
    origin: Option<[u32; 3]>,
    /// Sorted, deduplicated indices strictly below `repeats.1` whose
    /// `Instance` changed since `repeats.0`.
    dirty: Vec<u32>,
    /// Reusable scratch for per-row match indices in `Build`.
    same_from_scratch: Vec<Option<usize>>,
    /// Reusable scratch for entity-to-row lookup when rows shift.
    last_by_entity_scratch: og_core::IdMap<u64, usize>,
    /// Reusable scratch recording whether each row in `Build` was copied.
    row_copied_scratch: Vec<bool>,
}

/// A frame's models being built against the last frame's.
pub(crate) struct Build {
    kept: KeptModels,
    view: ModelsView,
    /// Whether static view state matches (allows copying non-LOD rows and
    /// LOD-matched rows even while the camera translates).
    static_reusable: bool,
    /// Whether camera position and projection also match (rotation-only
    /// camera movement keeps this true for 100% cache hit without LOD math).
    camera_same: bool,
    /// Per row of this frame, the matching index in `self.kept.last` whose
    /// inputs match bit for bit (keyed by `entity` when row indices shift due
    /// to spawns/despawns).
    same_from: Vec<Option<usize>>,
    /// Per row of this frame, whether it was copied from `last` (vs built).
    row_copied: Vec<bool>,
    /// True only when every row matched at the exact same positional index
    /// (required for whole-list zero-copy `repeats`).
    positional_all: bool,
    copied: usize,
    fresh: usize,
    hlod_copied: bool,
}

impl KeptModels {
    /// Nothing kept is copied again: a model was loaded or reloaded.
    pub(crate) fn forget(&mut self) {
        self.last.view = None;
        self.last.stored = false;
        self.repeats = None;
        self.dirty.clear();
    }

    /// The renderer's promise for this frame's list, moved to render origin
    /// `origin`, whose previous transforms are list `previous`'s
    /// transforms (`crate::present::fx::motion`; 0: none): its models'
    /// instances are the last list's (except `dirty_out`) when the prefix
    /// and origin held.
    pub(crate) fn promise(
        &mut self,
        origin: Vec3,
        previous: u64,
        dirty_out: &mut Vec<u32>,
    ) -> og_render::KeptInstances {
        dirty_out.clear();
        let origin = origin.to_array().map(f32::to_bits);
        let moved = self.origin.replace(origin) != Some(origin);
        let list = self.list;
        match self.repeats.filter(|_| !moved) {
            Some((from, count)) => {
                dirty_out.extend_from_slice(&self.dirty);
                og_render::KeptInstances {
                    list,
                    from,
                    count,
                    still: previous == from,
                }
            }
            None => og_render::KeptInstances {
                list,
                ..Default::default()
            },
        }
    }

    /// Starts this frame's models under `view` with `rows`.
    pub(crate) fn begin(mut self, view: ModelsView, rows: Vec<RowIn>) -> Build {
        let static_reusable = self.last.stored
            && self
                .last
                .view
                .is_some_and(|v| v.static_view == view.static_view);
        let camera_same = static_reusable
            && self
                .last
                .view
                .is_some_and(|v| v.camera_lod == view.camera_lod);
        let mut positional_all = rows.len() == self.last.rows.len();
        let mut same_from = std::mem::take(&mut self.same_from_scratch);
        same_from.clear();
        same_from.reserve(rows.len());
        let mut any_miss = false;
        let mut any_entity_shift = rows.len() != self.last.rows.len();
        for (i, r) in rows.iter().enumerate() {
            if let Some(l) = self.last.rows.get(i) {
                if l.same(r) {
                    same_from.push(Some(i));
                } else {
                    same_from.push(None);
                    positional_all = false;
                    any_miss = true;
                    if l.entity != r.entity {
                        any_entity_shift = true;
                    }
                }
            } else {
                same_from.push(None);
                positional_all = false;
                any_miss = true;
            }
        }
        if any_miss && any_entity_shift && !self.last.rows.is_empty() {
            let mut last_by_entity = std::mem::take(&mut self.last_by_entity_scratch);
            last_by_entity.clear();
            for (j, l) in self.last.rows.iter().enumerate() {
                if same_from.get(j) != Some(&Some(j)) {
                    last_by_entity.insert(l.entity, j);
                }
            }
            for (i, r) in rows.iter().enumerate() {
                if same_from[i].is_none()
                    && let Some(&j) = last_by_entity.get(&r.entity)
                    && self.last.rows[j].same(r)
                {
                    same_from[i] = Some(j);
                }
            }
            self.last_by_entity_scratch = last_by_entity;
        }
        let mut row_copied = std::mem::take(&mut self.row_copied_scratch);
        row_copied.clear();
        row_copied.reserve(rows.len());
        let next = &mut self.next;
        next.rows = rows;
        next.drew.clear();
        next.at.clear();
        next.hlod = None;
        next.instances.clear();
        next.keys.clear();
        next.levels.clear();
        next.impostors.clear();
        Build {
            kept: self,
            view,
            static_reusable,
            camera_same,
            same_from,
            row_copied,
            positional_all,
            copied: 0,
            fresh: 0,
            hlod_copied: false,
        }
    }
}

impl Build {
    pub(crate) fn rows(&self) -> &[RowIn] {
        &self.kept.next.rows
    }

    /// Copies the last frame's proxies when every row and the HLOD's
    /// `inputs` are as they were and its last walk changed no choice
    /// (`settled`); true when it did.
    pub(crate) fn copy_hlod(
        &mut self,
        scene: &mut og_render::RenderScene,
        keys: &mut Vec<(u64, u32)>,
        inputs: &[PlaceIn],
        settled: bool,
    ) -> bool {
        let last = &self.kept.last;
        let copy = self.camera_same
            && settled
            && self.positional_all
            && last.hlod.as_ref().is_some_and(|h| h.0 == inputs);
        if let (true, Some((_, from, to))) = (copy, &last.hlod) {
            append(last, scene, keys, *from, *to);
        }
        self.hlod_copied = copy;
        copy
    }

    /// The HLOD's proxies of this frame were drawn between `from` and now.
    pub(crate) fn hlod_drawn(
        &mut self,
        inputs: Vec<PlaceIn>,
        from: (usize, usize),
        scene: &og_render::RenderScene,
        keys: &[(u64, u32)],
    ) {
        let at = |instances, keys| At {
            instances,
            keys,
            impostors: 0,
        };
        let to = at(scene.objects.instances.len(), keys.len());
        self.kept.next.hlod = Some((inputs, at(from.0, from.1), to));
        self.kept.next.start = from.0;
    }

    /// Where the output of row `i` starts.
    pub(crate) fn start(&mut self, scene: &og_render::RenderScene, keys: &[(u64, u32)]) {
        self.kept.next.at.push(At {
            instances: scene.objects.instances.len(),
            keys: keys.len(),
            impostors: scene.objects.impostors.len(),
        });
    }

    /// Copies row `i`'s output from the last frame without re-running LOD
    /// selection when its inputs match and either the camera didn't translate
    /// or the row has no LODs (or is replaced).
    pub(crate) fn copy_row(
        &mut self,
        i: usize,
        replaced: bool,
        scene: &mut og_render::RenderScene,
        keys: &mut Vec<(u64, u32)>,
    ) -> Option<Option<u8>> {
        let last = &self.kept.last;
        if !self.static_reusable {
            return None;
        }
        let j = self.same_from[i]?;
        let d = last.drew[j];
        if d.replaced != replaced || !d.copyable || (!self.camera_same && d.has_lod && !replaced) {
            return None;
        }
        append(last, scene, keys, last.at[j], last.at[j + 1]);
        self.kept.next.drew.push(d);
        self.row_copied.push(true);
        self.copied += 1;
        Some((!replaced).then_some(d.level))
    }

    /// Copies row `i`'s output from the last frame after LOD selection confirms
    /// the row stayed on the exact same settled level while the camera moved.
    pub(crate) fn copy_row_at_level(
        &mut self,
        i: usize,
        level: u8,
        scene: &mut og_render::RenderScene,
        keys: &mut Vec<(u64, u32)>,
    ) -> bool {
        let last = &self.kept.last;
        if !self.static_reusable {
            return false;
        }
        let Some(j) = self.same_from[i] else {
            return false;
        };
        let d = last.drew[j];
        if d.replaced || !d.copyable || d.level != level {
            return false;
        }
        append(last, scene, keys, last.at[j], last.at[j + 1]);
        self.kept.next.drew.push(d);
        self.row_copied.push(true);
        self.copied += 1;
        true
    }

    /// Row `i` was built: replaced by a proxy or drawn at `level`;
    /// `copyable` when the next frame may copy it.
    pub(crate) fn built(&mut self, replaced: bool, level: u8, has_lod: bool, copyable: bool) {
        self.kept.next.drew.push(Drew {
            replaced,
            level,
            has_lod,
            copyable,
        });
        self.row_copied.push(false);
        self.fresh += 1;
    }

    /// Ends the frame: keeps what it drew for the next. A frame that
    /// copied everything keeps the last frame's lists as they are; one
    /// where only a few rows changed in place updates `last` in place and
    /// emits sparse `dirty` indices; one where most rows matched keeps its
    /// output so unchanged rows still reuse their instances.
    pub(crate) fn finish(self, scene: &og_render::RenderScene, keys: &[(u64, u32)]) -> KeptModels {
        let Build {
            mut kept,
            view,
            static_reusable,
            camera_same: _,
            same_from,
            row_copied,
            positional_all,
            copied,
            fresh,
            hlod_copied,
        } = self;
        kept.copied = copied;
        kept.copied_hlod = hlod_copied;
        kept.list += 1;
        kept.dirty.clear();
        let next = &mut kept.next;
        next.at.push(At {
            instances: scene.objects.instances.len(),
            keys: keys.len(),
            impostors: scene.objects.impostors.len(),
        });
        let hlod_same = hlod_copied || (kept.last.hlod.is_none() && next.hlod.is_none());
        let whole = static_reusable && fresh == 0 && hlod_same && positional_all;
        // Every model copied, from the start of both lists: the models'
        // instances are the last list's.
        if whole {
            kept.repeats = (next.start == 0 && kept.last.start == 0)
                .then(|| (kept.list - 1, scene.objects.instances.len()));
            kept.same_from_scratch = same_from;
            kept.row_copied_scratch = row_copied;
            return kept;
        }
        let matched = same_from.iter().filter(|s| s.is_some()).count();
        let static_still = kept
            .last
            .view
            .is_some_and(|v| v.static_view == view.static_view);
        next.view = Some(view);
        next.stored = static_still && 2 * matched >= same_from.len();
        let total = scene.objects.instances.len();
        let mut same_layout = false;
        let mut dirty_rows: Vec<usize> = Vec::new();
        if static_reusable
            && hlod_same
            && next.start == 0
            && kept.last.start == 0
            && kept.last.stored
            && kept.last.at.len() > 1
            && next.at.len() > 1
        {
            let common_rows = next.rows.len().min(kept.last.rows.len());
            let mut prefix = 0usize;
            let mut layout_ok =
                next.rows.len() == kept.last.rows.len() && next.at.len() == kept.last.at.len();
            let mut aborted = false;
            for i in 0..common_rows {
                let l0 = kept.last.at[i];
                let l1 = kept.last.at[i + 1];
                let n0 = next.at[i];
                let n1 = next.at[i + 1];
                if l0.instances != n0.instances || l1.instances != n1.instances {
                    layout_ok = false;
                    prefix = n0.instances.min(l0.instances);
                    break;
                }
                if !(same_from[i] == Some(i) && row_copied[i]) {
                    dirty_rows.push(i);
                    for idx in n0.instances..n1.instances {
                        kept.dirty.push(idx as u32);
                    }
                    if kept.dirty.len() * 4 > total.max(16) {
                        aborted = true;
                        layout_ok = false;
                        break;
                    }
                }
                prefix = n1.instances;
            }
            if aborted {
                kept.dirty.clear();
                kept.repeats = None;
            } else if layout_ok {
                same_layout = true;
                kept.repeats = Some((kept.list - 1, total));
            } else if prefix > 0 && kept.dirty.len() * 4 <= prefix.max(16) {
                kept.dirty.retain(|&idx| (idx as usize) < prefix);
                kept.repeats = Some((kept.list - 1, prefix));
            } else {
                kept.dirty.clear();
                kept.repeats = None;
            }
        } else {
            kept.repeats = None;
        }
        kept.same_from_scratch = same_from;
        kept.row_copied_scratch = row_copied;
        // Sparse in-place update of `kept.last`: avoids copying tens of
        // thousands of untouched `Instance` records back into `next`.
        if same_layout
            && next.stored
            && kept.last.instances.len() == total
            && kept.last.keys.len() == keys.len()
            && kept.last.levels.len() == total
        {
            let objects = &scene.objects;
            let mut impostors_dirty = kept.last.impostors.len() != objects.impostors.len();
            for &i in &dirty_rows {
                let l0 = kept.last.at[i];
                let l1 = kept.last.at[i + 1];
                let n0 = next.at[i];
                let n1 = next.at[i + 1];
                kept.last.instances[n0.instances..n1.instances]
                    .copy_from_slice(&objects.instances[n0.instances..n1.instances]);
                if l0.keys == n0.keys && l1.keys == n1.keys {
                    kept.last.keys[n0.keys..n1.keys].copy_from_slice(&keys[n0.keys..n1.keys]);
                } else {
                    kept.last.keys.clear();
                    kept.last.keys.extend_from_slice(keys);
                }
                for (offset, dst) in kept.last.levels[n0.instances..n1.instances]
                    .iter_mut()
                    .enumerate()
                {
                    let idx = n0.instances + offset;
                    *dst = objects.instance_levels.get(idx).copied().unwrap_or(u8::MAX);
                }
                if l0.impostors != l1.impostors || n0.impostors != n1.impostors {
                    impostors_dirty = true;
                }
            }
            if impostors_dirty {
                kept.last.impostors.clear();
                kept.last.impostors.extend_from_slice(&objects.impostors);
            }
            kept.last.view = next.view;
            std::mem::swap(&mut kept.last.rows, &mut kept.next.rows);
            std::mem::swap(&mut kept.last.drew, &mut kept.next.drew);
            std::mem::swap(&mut kept.last.at, &mut kept.next.at);
            return kept;
        }
        if next.stored {
            let objects = &scene.objects;
            next.instances.extend_from_slice(&objects.instances);
            next.keys.extend_from_slice(keys);
            next.levels.extend_from_slice(&objects.instance_levels);
            next.levels.resize(objects.instances.len(), u8::MAX);
            next.impostors.extend_from_slice(&objects.impostors);
        }
        std::mem::swap(&mut kept.last, &mut kept.next);
        kept
    }
}

/// Appends `last`'s output between `from` and `to` to this frame's.
fn append(
    last: &Frame,
    scene: &mut og_render::RenderScene,
    keys: &mut Vec<(u64, u32)>,
    from: At,
    to: At,
) {
    let objects = &mut scene.objects;
    let at = objects.instances.len();
    let range = from.instances..to.instances;
    objects
        .instances
        .extend_from_slice(&last.instances[range.clone()]);
    // The cluster path's levels, as the builder leaves them: up to the
    // last instance that has one, `u8::MAX` before it for those without.
    let levels = &last.levels[range];
    if let Some(j) = levels.iter().rposition(|&l| l != u8::MAX) {
        objects.instance_levels.resize(at, u8::MAX);
        objects.instance_levels.extend_from_slice(&levels[..=j]);
    }
    keys.extend_from_slice(&last.keys[from.keys..to.keys]);
    objects
        .impostors
        .extend_from_slice(&last.impostors[from.impostors..to.impostors]);
}
