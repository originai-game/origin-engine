//! og.Model.sway: how far a placed model takes the wind. Its parts bend on
//! og-render's meshlet path (`meshlet_sway.wgsl`, the one response every
//! vegetation tier shares: the trunk leans by the simulated wind field
//! with its gusts, motors and trample, its branches swing about their
//! pivots and its leaves flutter), the instance carrying the sway. A part
//! whose mesh carries no foliage (a glTF made without it) is given a
//! trunk's: every vertex bends about the model's root by its height over
//! the mesh's top. Left alone, a plant the cook grew sways in a lifelike
//! world and nothing else does. Presentation only: nothing here reads or writes the
//! world.

use og_core::IdMap;
use og_render::{MeshHandle, RenderScene};
use std::collections::HashSet;

/// A loaded model as the wind meets it.
#[derive(Clone, Copy)]
pub(crate) struct SwayModel {
    /// Its top above its origin (its bounds' max y): how high an
    /// impostor's sway reaches.
    pub top: f32,
    /// Whether the cook gave every part of it foliage: a grown plant, not
    /// a house with ivy on it.
    pub plant: bool,
}

/// The swaying models' state.
#[derive(Default)]
pub(crate) struct SwayModels {
    /// Each model as the wind meets it, by asset bits.
    pub models: IdMap<u64, SwayModel>,
    /// The meshes a trunk's foliage was asked for.
    trunks: HashSet<MeshHandle>,
}

impl SwayModels {
    /// How far a model takes the wind: `written` when a game wrote it
    /// (0 or above), else 1 for a plant in a `lifelike` world.
    pub fn of(&self, asset: u64, written: f32, lifelike: bool) -> f32 {
        if written >= 0.0 {
            return written;
        }
        let plant = lifelike && self.models.get(&asset).is_some_and(|m| m.plant);
        f32::from(u8::from(plant))
    }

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
