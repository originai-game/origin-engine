//! What the geometry scenes build their meshes with: a placed mesh, a plain
//! material, and a height field made from attribute arrays.

use glam::{Mat4, Vec3};
use og_render::geometry::{self, BufferAttributes};
use og_render::{MeshData, RenderScene, StandardMaterial};

/// `mesh` in `scene` with material `m` at `t`.
pub(super) fn put(scene: &mut RenderScene, mesh: MeshData, m: StandardMaterial, t: Mat4) {
    let mesh = scene.add_mesh(mesh);
    let h = scene.add_standard_material(m);
    scene.add_instance(mesh, h, t);
}

/// A plain material of colour (r, g, b), roughness 0.5.
pub(super) fn colour(r: f32, g: f32, b: f32) -> StandardMaterial {
    StandardMaterial {
        color: Vec3::new(r, g, b),
        roughness: 0.5,
        ..Default::default()
    }
}

/// A terrain-like height field of `n`×`n` cells over `size` metres, as the
/// og.render.bufferGeometry a game makes: positions, uvs, vertex colours
/// (grass in the hollows, rock and snow on the tops) and indices, its
/// normals computed (`geometry::buffer_geometry`).
pub(super) fn terrain_patch(n: u32, size: f32) -> MeshData {
    let mut positions = Vec::with_capacity(((n + 1) * (n + 1) * 3) as usize);
    let mut uvs = Vec::new();
    let mut colors = Vec::new();
    for j in 0..=n {
        for i in 0..=n {
            let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
            let (x, z) = ((u - 0.5) * size, (v - 0.5) * size);
            let y = 0.5 * (x * 1.6).sin() * (z * 1.3).cos() + 0.25 * (x * 0.7 - z * 2.1).sin();
            positions.extend([x, y, z]);
            uvs.extend([u, v]);
            let t = ((y + 0.75) / 1.5).clamp(0.0, 1.0);
            colors.extend([0.25 + 0.7 * t * t, 0.5 + 0.4 * t * t, 0.2 + 0.75 * t * t]);
        }
    }
    let mut indices = Vec::new();
    let row = n + 1;
    for j in 0..n {
        for i in 0..n {
            let a = j * row + i;
            // Counter-clockwise seen from above (+y).
            indices.extend([a, a + row, a + 1, a + 1, a + row, a + row + 1]);
        }
    }
    geometry::buffer_geometry(&BufferAttributes {
        positions: &positions,
        uvs: Some(&uvs),
        colors: Some(&colors),
        indices: Some(&indices),
        ..Default::default()
    })
    .expect("a valid height field")
}
