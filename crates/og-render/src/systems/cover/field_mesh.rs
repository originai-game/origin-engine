//! A cover's mesh as the cover field sees it from afar: how much of the
//! ground a copy hides, in which colour, and, for a tree, its crown.
//! Measured once per mesh revision from the scene's vertices.

use glam::{Vec2, Vec3};
use std::collections::HashMap;

/// A mesh from afar, in its own units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct MeshLook {
    /// Its bounding sphere about its origin (what a copy's reach is
    /// measured by, `cover_place::reach`) and its top.
    pub radius: f32,
    pub top: f32,
    /// Its box's half extents along x and z: the ground it stands over.
    pub half: Vec2,
    /// Its triangles' area seen from above, summed (a face behind
    /// another counts again).
    pub seen: f32,
    /// Its vertex colours' mean as seen from above.
    pub color: Vec3,
}

impl MeshLook {
    /// The ground one copy at `scale` hides from above (m²): the
    /// footprint of its box, as much of it as its faces cover laid at
    /// random over it.
    pub(crate) fn hidden(&self, scale: f32) -> f32 {
        let footprint = std::f32::consts::PI * self.half.x * self.half.y;
        if footprint <= 0.0 {
            return 0.0;
        }
        footprint * (1.0 - (-self.seen / footprint).exp()) * scale * scale
    }
}

/// Measures a mesh's look.
fn measure(mesh: &crate::MeshData) -> Option<MeshLook> {
    let v = &mesh.vertices;
    if v.is_empty() {
        return None;
    }
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in v {
        lo = lo.min(Vec3::from(p.position));
        hi = hi.max(Vec3::from(p.position));
    }
    let (centre, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
    let (mut seen, mut tint) = (0.0f32, Vec3::ZERO);
    for tri in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = tri.map(|i| i as usize);
        if a >= v.len() || b >= v.len() || c >= v.len() {
            continue;
        }
        let at = |i: usize| Vec3::from(v[i].position);
        let area = 0.5 * (at(b) - at(a)).cross(at(c) - at(a)).y.abs();
        let tone = |i: usize| Vec3::new(v[i].color[0], v[i].color[1], v[i].color[2]);
        seen += area;
        tint += (tone(a) + tone(b) + tone(c)) * (area / 3.0);
    }
    Some(MeshLook {
        radius: centre.length() + half.length(),
        top: centre.y + half.y,
        half: Vec2::new(half.x, half.z),
        seen,
        color: if seen > 0.0 { tint / seen } else { Vec3::ONE },
    })
}

/// The looks measured so far, by mesh index and revision.
#[derive(Default)]
pub(crate) struct MeshLooks {
    looks: HashMap<(usize, u64), Option<MeshLook>>,
}

impl MeshLooks {
    /// `mesh`'s look in `scene` (`None`: no vertices).
    pub(crate) fn of(
        &mut self,
        scene: &crate::RenderScene,
        mesh: crate::MeshHandle,
    ) -> Option<MeshLook> {
        let key = (mesh.index(), scene.mesh_revision(mesh.index()));
        *self
            .looks
            .entry(key)
            .or_insert_with(|| scene.mesh(mesh).and_then(measure))
    }

    /// Forgets the meshes no cover of `scene` names.
    pub(crate) fn keep(&mut self, scene: &crate::RenderScene) {
        let named: std::collections::HashSet<(usize, u64)> = scene
            .world
            .scatters
            .iter()
            .map(|d| (d.mesh.index(), scene.mesh_revision(d.mesh.index())))
            .collect();
        self.looks.retain(|k, _| named.contains(k));
    }
}

/// A material's colour from afar (linear): its base colour times its
/// texture's mean.
pub(crate) fn material_color(scene: &crate::RenderScene, material: crate::MaterialHandle) -> Vec3 {
    let Some(m) = scene.standard_material(material) else {
        return Vec3::ONE;
    };
    let map = crate::TextureHandle::from_slot(m.map)
        .and_then(|t| scene.texture_mean(t))
        .unwrap_or(Vec3::ONE);
    m.color * map
}
