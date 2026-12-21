//! Coarser levels of the meshes made at run time: a geometry drawn as
//! scattered copies without levels of its own gets the engine's
//! (`og_render::lod::levels`), built once per revision of its mesh and
//! freed with it. Rendering only: a level never reaches the simulation.

use super::*;
use og_render::MeshData;

/// What the scatter draws coarser for `mesh` (a geometry's, at `index` in
/// `RenderState::geometries`): its levels as further meshes of the scene
/// and each one's measured error in the mesh's units. None for a dynamic
/// geometry (it would be reduced again every update), a foliage mesh
/// (its wind streams are the vertices' own) or one too small to gain.
pub(crate) fn auto_levels(
    rs: &mut RenderState,
    index: usize,
    mesh: MeshHandle,
) -> crate::present::extract::ScatterLods {
    let none = [None; 2];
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
        .map(|(indices, error)| (level_mesh(data, &indices), error))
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

/// A level's own mesh: the vertices its indices use, in first use order.
fn level_mesh(full: &MeshData, indices: &[u32]) -> MeshData {
    let mut slot = vec![u32::MAX; full.vertices.len()];
    let mut vertices = Vec::new();
    let indices = indices
        .iter()
        .map(|&i| {
            let s = &mut slot[i as usize];
            if *s == u32::MAX {
                *s = vertices.len() as u32;
                vertices.push(full.vertices[i as usize]);
            }
            *s
        })
        .collect();
    MeshData { vertices, indices }
}
