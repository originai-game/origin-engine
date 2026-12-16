//! Retained per-scene render world owned by [`crate::Renderer`]: uploaded GPU
//! assets, binned instance records, retained render-phase caches, visibility
//! state, render bundles, and per-scene lookup tables.

use super::*;

/// Persistent GPU-side mirror of the active [`crate::RenderScene`].
pub(crate) struct RenderWorld {
    pub(crate) cache: SceneCache,
    /// The instance records every pass that draws meshes reads: this
    /// frame's and the previous frame's, the skinned instances', the joint
    /// palette, the sway and the debris moved on the GPU.
    pub(crate) instances: InstanceRecords,
    /// Retained render-phase caches (`phases.rs`).
    pub(crate) phases: phases::RetainedPhases,
    /// Visibility: where instances are culled, and the GPU culling, indirect
    /// draws and meshlets every view registers into.
    pub(crate) visibility: Visibility,
    /// The passes' parts whose draws repeat, each recorded once into a
    /// render bundle (`gpu/bundle.rs`).
    pub(crate) bundles: crate::gpu::bundle::Bundles,
    /// The conformed colours' hash table the stylise quantiser reads
    /// (`stylise::conformed_table`) and the scene revision it was made at.
    pub(crate) conformed: (u64, wgpu::TextureView),
    /// The paint canvas's mean height and spread (linear red; the
    /// watercolour wash reads the paper's relief in those units), and the
    /// texture slot and revision they were measured from.
    pub(crate) canvas_stats: (Option<(usize, u64)>, [f32; 2]),
    /// What the loaded materials and meshes were read at (their counts,
    /// whether every batch takes the effect shader and the decals'
    /// derivatives), then a batch for each loaded material on each kind
    /// of mesh it can draw and its skinned batch
    /// ([`crate::Renderer::loaded_batches`]): what [`crate::Renderer::warm`]
    /// makes the pipelines of before any instance does.
    pub(crate) loaded: (crate::LoadedKey, Vec<Batch>, Vec<Batch>),
}

impl RenderWorld {
    /// Resets per-scene retained caches and instance tracking when switching
    /// to a different [`crate::RenderScene`].
    pub(crate) fn reset_scene(&mut self, scene_id: u64) {
        self.cache = SceneCache {
            scene_id,
            ..Default::default()
        };
        self.instances.previous_sway.clear();
        self.instances.sway_serial = None;
        self.instances.sway_rev = None;
        self.instances.sway_structure_rev = None;
        self.instances.prev_dirty_slots.clear();
        self.instances.prev_synced_key = None;
        self.instances.prev_synced_serial = None;
        self.instances.meshlet_levels_key = None;
        self.instances.last_changed_valid = false;
        self.phases = Default::default();
        self.bundles.clear();
        if let Some(m) = &mut self.visibility.meshlet {
            m.reset_scene();
        }
        if let Some(gc) = &mut self.visibility.gpu_cull {
            gc.reset_scene();
        }
    }
}
