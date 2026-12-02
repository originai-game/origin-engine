//! The weather scenes' generated textures and cloth: a sheet hung in
//! folds, a market stall's striped valance, and the value noise and
//! texture helpers the weather scenes (`review::weather`) draw their
//! ground with.

use glam::{Mat4, Vec3};
use og_render::{ColorSpace, MeshData, Mips, RenderScene, StandardMaterial, TextureData, Vertex};

/// Smooth value noise over the plane (0..1), wrapping every `period` cells.
fn value_noise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let hash = |i: i32, j: i32| {
        let (i, j) = (i.rem_euclid(period) as u32, j.rem_euclid(period) as u32);
        let mut h = i.wrapping_mul(0x8da6_b343)
            ^ j.wrapping_mul(0xd816_3841)
            ^ seed.wrapping_mul(0xcb1a_b31f);
        h ^= h >> 13;
        h = h.wrapping_mul(0x5bd1_e995);
        h ^= h >> 15;
        (h & 0xffff) as f32 / 65535.0
    };
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = hash(ix, iy) + (hash(ix + 1, iy) - hash(ix, iy)) * u;
    let b = hash(ix, iy + 1) + (hash(ix + 1, iy + 1) - hash(ix, iy + 1)) * u;
    a + (b - a) * v
}

/// Three octaves of [`value_noise`], tileable over the unit square.
pub(crate) fn fbm(u: f32, v: f32, cells: i32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut c = cells;
    for k in 0..3 {
        sum += amp * value_noise(u * c as f32, v * c as f32, c, seed + k);
        amp *= 0.5;
        c *= 2;
    }
    sum / 0.875
}

/// A `size` square texture of `f` over its uvs (0..1).
pub(crate) fn texture(
    size: u32,
    color_space: ColorSpace,
    f: impl Fn(f32, f32) -> [f32; 3],
) -> TextureData {
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let c = f(
                (x as f32 + 0.5) / size as f32,
                (y as f32 + 0.5) / size as f32,
            );
            rgba.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
            rgba.push(255);
        }
    }
    TextureData {
        width: size,
        height: size,
        rgba,
        color_space,
        mips: Mips::Generate,
    }
}

/// `mesh` at `t` in a material of its own.
pub(crate) fn put(
    scene: &mut RenderScene,
    mesh: og_render::MeshHandle,
    m: StandardMaterial,
    t: Mat4,
) {
    let h = scene.add_standard_material(m);
    scene.add_instance(mesh, h, t);
}

/// [`drape`] over `nx` by `ny` cells.
pub(crate) fn drape_grid(w: f32, h: f32, nx: u32, ny: u32) -> MeshData {
    let at = |u: f32, v: f32| {
        // Broad, rounded folds a hand and a half apart, deepening towards
        // the hem, with a slower swell across them (a hung curtain).
        let depth = 0.05 + 0.06 * v;
        let x = (u - 0.5) * w;
        let z = depth * (u * 5.0 * std::f32::consts::TAU).sin()
            + 0.3 * depth * (u * 9.0 * std::f32::consts::TAU + v * 2.0).sin()
            + 0.06 * (u * 1.5 * std::f32::consts::TAU + 0.8).sin();
        Vec3::new(x * (1.0 - 0.06 * v), h * (1.0 - v), z)
    };
    let mut vertices = Vec::new();
    for j in 0..=ny {
        for i in 0..=nx {
            let (u, v) = (i as f32 / nx as f32, j as f32 / ny as f32);
            let e = 1e-3;
            let du = at(u + e, v) - at(u - e, v);
            let dv = at(u, v + e) - at(u, v - e);
            let n = dv.cross(du).normalize();
            vertices.push(Vertex {
                position: at(u, v).to_array(),
                normal: n.to_array(),
                uv: [u, v],
                color: [1.0; 4],
                tangent: [0.0; 4],
            });
        }
    }
    let mut indices = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            let a = j * (nx + 1) + i;
            let b = a + nx + 1;
            indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    MeshData { vertices, indices }
}

/// A market stall's valance: a strip of red and cream striped canvas
/// `w` metres long, `h` deep, hung in folds from its top edge at its
/// origin (stripes across it, 25 cm each).
pub fn valance(
    scene: &mut RenderScene,
    w: f32,
    h: f32,
) -> (og_render::MeshHandle, og_render::MaterialHandle) {
    let stripes = (w / 0.25).round().max(1.0);
    let canvas = texture(256, ColorSpace::Srgb, |u, v| {
        let weave = 0.92 + 0.08 * fbm(u, v, 32, 53);
        let red = [0.62, 0.1, 0.08];
        let cream = [0.86, 0.8, 0.66];
        let c = if (u * 2.0).fract() < 0.5 { red } else { cream };
        // The hem's band a shade darker.
        let hem = if v > 0.82 { 0.8 } else { 1.0 };
        c.map(|x| x * weave * hem)
    });
    let mut mesh = drape_grid(w, h, (stripes as u32) * 6, 8);
    for v in &mut mesh.vertices {
        v.uv[0] *= stripes / 2.0;
    }
    let mesh = scene.add_mesh(mesh);
    let map = scene.add_texture(canvas).slot();
    let material = scene.add_standard_material(StandardMaterial {
        color: Vec3::ONE,
        map,
        roughness: 0.9,
        sheen: 0.6,
        sheenColor: Vec3::splat(0.12),
        sheenRoughness: 0.8,
        side: 2,
        ..Default::default()
    });
    (mesh, material)
}
