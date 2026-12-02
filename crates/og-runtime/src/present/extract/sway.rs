//! og.Model.sway: how far a placed model takes the wind. Its parts bend on
//! og-render's meshlet path (`meshlet_sway.wgsl`, the one response every
//! vegetation tier shares: the trunk leans by the simulated wind field
//! with its gusts, motors and trample, its branches swing about their
//! pivots and its leaves flutter), the instance carrying the sway. A part
//! whose mesh carries no foliage (a glTF made without it) is given a
//! trunk's: every vertex bends about the model's root by its height over
//! the mesh's top. Presentation only: nothing here reads or writes the
//! world.

use og_core::IdMap;
use og_render::{MeshHandle, RenderScene};
use std::collections::HashSet;

/// The swaying models' state.
#[derive(Default)]
pub(crate) struct SwayModels {
    /// Each model's top above its origin (its bounds' max y), by asset
    /// bits: how high an impostor's sway reaches.
    pub tops: IdMap<u64, f32>,
    /// The meshes a trunk's foliage was asked for.
    trunks: HashSet<MeshHandle>,
}

impl SwayModels {
    /// Gives `mesh` a trunk's foliage when it has none, once.
    pub fn trunk(&mut self, scene: &mut RenderScene, mesh: MeshHandle) {
        if scene.mesh_foliage(mesh).is_some() || !self.trunks.insert(mesh) {
            return;
        }
        let Some(data) = scene.mesh(mesh) else {
            return;
        };
        let top = data
            .vertices
            .iter()
            .map(|v| v.position[1])
            .fold(0.0f32, f32::max);
        let count = data.vertices.len();
        if top > 0.0 {
            scene.set_mesh_foliage(
                mesh,
                Some(og_render::meshlet::MeshFoliage::trunk(count, top)),
            );
        }
    }
}
