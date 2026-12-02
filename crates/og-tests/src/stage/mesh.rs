//! Building blocks for meshes a scene makes itself: a mesh moved by a
//! matrix ([`transformed`]), a quad ([`quad`]), matte and glowing
//! materials ([`matte`], [`glow`]), and a mesh placed in its own material
//! ([`put`]).

use glam::{Mat3, Mat4, Vec3};
use og_render::{MeshData, RenderScene, StandardMaterial, shapes};

/// A mesh with every vertex moved by `m` (positions, normals).
pub fn transformed(mut mesh: MeshData, m: Mat4) -> MeshData {
    let n = Mat3::from_mat4(m).inverse().transpose();
    for v in &mut mesh.vertices {
        v.position = m.transform_point3(Vec3::from(v.position)).to_array();
        v.normal = (n * Vec3::from(v.normal)).normalize_or_zero().to_array();
    }
    mesh
}

/// A quad `a b c d`, counter-clockwise seen from its front.
pub fn quad(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> MeshData {
    let mut mesh = shapes::plane(1.0, 1.0);
    let normal = (b - a).cross(d - a).normalize();
    // shapes::plane's corners: (-,-) (+,-) (+,+) (-,+) in x and z, wound
    // 0 2 1, 0 3 2 for +y; here a b c d with the winding a b c, a c d.
    for (v, p) in mesh.vertices.iter_mut().zip([a, b, c, d]) {
        v.position = p.to_array();
        v.normal = normal.to_array();
    }
    mesh.indices = vec![0, 1, 2, 0, 2, 3];
    mesh
}

/// A non-metal of `color` and `roughness`.
pub fn matte(color: Vec3, roughness: f32) -> StandardMaterial {
    StandardMaterial {
        color,
        roughness,
        ..Default::default()
    }
}

/// A black surface glowing `color` at `strength`.
pub fn glow(color: Vec3, strength: f32) -> StandardMaterial {
    StandardMaterial {
        color: Vec3::ZERO,
        emissive: color,
        emissiveIntensity: strength,
        ..Default::default()
    }
}

/// `mesh` in `scene` in a material of its own, `m`, at `t`.
pub fn put(scene: &mut RenderScene, mesh: MeshData, m: StandardMaterial, t: Mat4) {
    let mesh = scene.add_mesh(mesh);
    let h = scene.add_standard_material(m);
    scene.add_instance(mesh, h, t);
}
