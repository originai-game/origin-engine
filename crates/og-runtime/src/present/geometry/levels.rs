//! Coarser levels of the meshes made at run time: a geometry drawn as
//! scattered copies without levels of its own gets the engine's
//! (`og_render::lod::levels`), built once per revision of its mesh and
//! freed with it. A cooked model's level whose clusters draw it is made
//! here too, once something draws it another way ([`Unmade`]). Rendering
//! only: a level never reaches the simulation.

use super::*;
use og_render::MaterialHandle;
use og_render::meshlet::level_mesh;

/// What the scatter draws coarser for `mesh` (a geometry's, at `index` in
/// `RenderState::geometries`): its levels as further meshes of the scene
/// and each one's measured error in the mesh's units. None for a dynamic
/// geometry (it would be reduced again every update), a foliage mesh
/// (its wind streams are the vertices' own) or one too small to gain.
pub(crate) fn auto_levels(
    rs: &mut RenderState,
    index: usize,
    mesh: MeshHandle,
) -> og_render::ScatterLevels {
    let none = og_render::ScatterLevels::default();
    if rs.geo.dynamic.contains(&index) || rs.scene.mesh_foliage(mesh).is_some() {
        drop_levels(rs, mesh);
        return none;
    }
    let rev = rs.scene.mesh_revision(mesh.index());
    if let Some((r, levels)) = rs.geo.levels.get(&mesh.index())
        && *r == rev
    {
        return *levels;
    }
    drop_levels(rs, mesh);
    let Some(data) = rs.scene.mesh(mesh) else {
        return none;
    };
    let made: Vec<_> = og_render::lod::levels(&data.vertices, &data.indices)
        .into_iter()
        .map(|(indices, error)| {
            let (level, _) = level_mesh(&data.vertices, None, 1.0, indices.into_iter());
            (level, error)
        })
        .collect();
    let mut levels = none;
    for (to, (level, error)) in levels.iter_mut().zip(made) {
        *to = Some((rs.scene.add_mesh(level), error.max(f32::MIN_POSITIVE)));
    }
    rs.geo.levels.insert(mesh.index(), (rev, levels));
    levels
}

/// Frees the levels made for `mesh`, with it or before making them again.
pub(super) fn drop_levels(rs: &mut RenderState, mesh: MeshHandle) {
    if let Some((_, levels)) = rs.geo.levels.remove(&mesh.index()) {
        for (level, _) in levels.into_iter().flatten() {
            rs.scene.remove_mesh(level);
        }
    }
}

/// A cooked model's coarser level that holds no geometry yet: the clusters
/// of `full` draw it, and its own mesh serves only what they do not (a worn
/// or see-through model, a level's own material, a ground cover's copies).
#[derive(Clone, Copy)]
pub(crate) struct Unmade {
    /// The full mesh, which holds every level's vertices, and its material.
    pub full: (MeshHandle, MaterialHandle),
    /// The material the level draws with.
    pub material: MaterialHandle,
    pub level: usize,
    /// Its error in the mesh's units.
    pub error: f32,
    /// Whether the cook gave the mesh foliage (not a swaying trunk's).
    pub foliage: bool,
}

impl GeoState {
    /// The triangles of level mesh `mesh`, made or not.
    pub(crate) fn level_triangles(
        &self,
        scene: &og_render::RenderScene,
        mesh: MeshHandle,
    ) -> usize {
        let unmade = self.unmade.get(&mesh).and_then(|u| {
            let clusters = scene.mesh_clusters(u.full.0)?;
            Some(clusters.level_indices(u.level, u.error).len())
        });
        unmade
            .or_else(|| Some(scene.mesh(mesh)?.indices.len()))
            .map_or(1, |n| n / 3)
    }

    /// Makes level mesh `mesh` before it is drawn, unless it is made.
    pub(crate) fn make_level(&mut self, scene: &mut og_render::RenderScene, mesh: MeshHandle) {
        let Some(u) = self.unmade.remove(&mesh) else {
            return;
        };
        let full = u.full.0;
        let (Some(data), Some(clusters)) = (scene.mesh(full), scene.mesh_clusters(full)) else {
            return;
        };
        let foliage = scene.mesh_foliage(full).filter(|_| u.foliage);
        let scale = foliage.and_then(|f| f.level_scales.get(u.level));
        let (level, sources) = level_mesh(
            &data.vertices,
            foliage.map(|f| &f.vertices[..]),
            scale.copied().unwrap_or(1.0),
            clusters.level_indices(u.level, u.error).into_iter(),
        );
        let foliage = foliage.map(|f| f.of_level(&sources));
        scene.set_mesh(mesh, level);
        if foliage.is_some() {
            scene.set_mesh_foliage(mesh, foliage);
        }
        scene.set_mesh_levels(&[u.full, (mesh, u.material)]);
    }
}
