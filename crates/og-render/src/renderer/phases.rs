//! Retained per-scene render-phase caches: cached batch lists, transparent bin
//! indices, pre-sorted opaque camera phase lists, foliage sway bounds, and
//! pipeline/filter-sync gates.

use super::*;

/// Pre-folded per-batch summary flags computed once when `CachedBatches` rebuilds.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct BatchSummary {
    pub(crate) any_outline: bool,
    pub(crate) widest_outline: f32,
    pub(crate) any_foliage: bool,
    pub(crate) any_shader: bool,
    pub(crate) any_simulated: bool,
    pub(crate) any_occluder: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct BatchesKey {
    pub(crate) scene_id: u64,
    pub(crate) structure_rev: u64,
    pub(crate) asset_rev: u64,
    pub(crate) material_serial: u64,
    pub(crate) meshlet_serial: u64,
    pub(crate) foliage_serial: u64,
    pub(crate) mesh_count: usize,
    pub(crate) material_count: usize,
}

#[derive(Default)]
pub(crate) struct CachedBatches {
    pub(crate) key: Option<BatchesKey>,
    pub(crate) style: Option<crate::MaterialStyle>,
    pub(crate) bounds_rev: u64,
    pub(crate) revision: u64,
    pub(crate) batches: Vec<Batch>,
    pub(crate) transparent_runs: Vec<u32>,
    pub(crate) summary: BatchSummary,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct OpaqueListKey {
    pub(crate) scene_id: u64,
    pub(crate) structure_rev: u64,
    pub(crate) batches_rev: u64,
    pub(crate) asset_rev: u64,
    pub(crate) slab_rev: u64,
    pub(crate) mask: u32,
    pub(crate) meshlet_hash: u64,
    pub(crate) bindless_ready: bool,
    pub(crate) bindless_pipe_mask: u16,
    pub(crate) frame_features: crate::pipeline_features::Features,
    pub(crate) lightmap_rev: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct OpaqueFrameKey {
    pub(crate) opaque_gen: u64,
    pub(crate) bounds_rev: u64,
    pub(crate) cull_n: u32,
    pub(crate) pass_index: u32,
    pub(crate) frustum_hash: u64,
    pub(crate) mdi_enabled: bool,
}

/// Retained pre-sorted opaque camera phase list for GPU-culled scenes:
/// - Moving camera: filters `sorted_opaque` by `b.reaches(planes)` in O(R)
///   with zero `sort_opaque_ranges` sort.
/// - Still camera: reuses `last_ranges` and `last_scene_draws` in O(1).
#[derive(Default)]
pub(crate) struct OpaquePhaseCache {
    pub(crate) list_key: Option<OpaqueListKey>,
    pub(crate) opaque_gen: u64,
    pub(crate) sorted_opaque: Vec<u32>,
    /// Number of leading entries in `sorted_opaque` that are bindless-eligible.
    pub(crate) bindless_count: usize,
    pub(crate) frame_key: Option<OpaqueFrameKey>,
    pub(crate) last_ranges: Vec<(u32, u32, u32)>,
    pub(crate) last_scene_draws: Vec<(u32, u32, u32, i32)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct PipelinesCheckKey {
    pub(crate) scene_id: u64,
    pub(crate) structure_rev: u64,
    pub(crate) batches_rev: u64,
    pub(crate) asset_rev: u64,
    pub(crate) material_serial: u64,
    pub(crate) samples: u32,
    pub(crate) frame_features: crate::pipeline_features::Features,
    pub(crate) bindless_active: bool,
    pub(crate) mdi_prepass: bool,
    pub(crate) need_prepass: bool,
    pub(crate) object_space: bool,
    pub(crate) lightmap_rev: u64,
}

pub(crate) type FullMeshesKey = (u64, u64, u64, u64, u64);
pub(crate) type FoliageSwayKey = (u64, u64, u64, u64, u64, u64, usize, u64);

/// All retained phase caches owned by the renderer for the current scene.
#[derive(Default)]
pub(crate) struct RetainedPhases {
    pub(crate) batches: CachedBatches,
    pub(crate) opaque: OpaquePhaseCache,
    pub(crate) full_meshes_key: Option<FullMeshesKey>,
    pub(crate) foliage_sway: Vec<f32>,
    pub(crate) foliage_sway_key: Option<FoliageSwayKey>,
    pub(crate) pipelines_key: Option<PipelinesCheckKey>,
    pub(crate) pipelines_pending: bool,
    pub(crate) texture_filter_key: Option<(u64, u64, usize)>,
}

impl RetainedPhases {
    pub(crate) fn summary(&self) -> BatchSummary {
        self.batches.summary
    }
}
