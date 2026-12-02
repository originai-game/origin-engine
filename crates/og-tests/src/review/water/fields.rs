//! Water's surface fields side by side: a pool of each in one frame
//! (`water-fields`), and two planar reflections at once with a material
//! shader reading the first (`water-planar-two`).

use crate::fork_scenes::{plain_ground, sky};
use crate::registry::GfxScene;
use crate::scenes::texture;
use glam::{Mat4, Vec2, Vec3};
use og_render::{
    Camera, ColorSpace, MaterialShader, MeshData, StandardMaterial, Vertex, Water, shapes,
};

/// A flat grid mesh over `[x0, x1] × [z0, z1]` at height 0, facing up,
/// `n` quads along its longer side; its uv are its metres.
fn strip(x0: f32, x1: f32, z0: f32, z1: f32, n: u32) -> MeshData {
    let mut m = MeshData::default();
    let (nx, nz) = if (x1 - x0) >= (z1 - z0) {
        (n, ((n as f32 * (z1 - z0) / (x1 - x0)).ceil() as u32).max(1))
    } else {
        (((n as f32 * (x1 - x0) / (z1 - z0)).ceil() as u32).max(1), n)
    };
    for j in 0..=nz {
        for i in 0..=nx {
            let x = x0 + (x1 - x0) * i as f32 / nx as f32;
            let z = z0 + (z1 - z0) * j as f32 / nz as f32;
            m.vertices.push(Vertex {
                position: [x, 0.0, z],
                normal: [0.0, 1.0, 0.0],
                uv: [x, z],
                color: [1.0; 4],
                tangent: [1.0, 0.0, 0.0, 1.0],
            });
        }
    }
    for j in 0..nz {
        for i in 0..nx {
            let a = j * (nx + 1) + i;
            let b = a + nx + 1;
            m.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    m
}

/// A tiling tangent-space ripple map (linear; red +x, green +z, blue up):
/// the normals of `sin(2πu·3) · sin(2πv·2)` bumps.
fn ripple_map(scene: &mut og_render::RenderScene) -> og_render::TextureHandle {
    let tau = std::f32::consts::TAU;
    scene.add_texture(texture(128, ColorSpace::Linear, |u, v| {
        let (a, b) = (3.0 * tau, 2.0 * tau);
        let dx = a * (a * u).cos() * (b * v).sin() * 0.06;
        let dz = b * (a * u).sin() * (b * v).cos() * 0.06;
        let n = Vec3::new(-dx, -dz, 1.0).normalize();
        let e = |c: f32| ((c * 0.5 + 0.5) * 255.0).round() as u8;
        [e(n.x), e(n.y), e(n.z), 255]
    }))
}

/// The pools' water level, their half size, and where each stands (xz).
const LEVEL: f32 = 0.4;
const HALF: f32 = 3.0;
const MESH_POOL: Vec2 = Vec2::new(-3.5, 1.5);
const RIPPLE_POOL: Vec2 = Vec2::new(3.5, 1.5);
const FRESNEL_POOL: Vec2 = Vec2::new(-3.5, -6.0);
const GLINT_POOL: Vec2 = Vec2::new(3.5, -6.0);
/// The camera of `water-fields`.
const FIELDS_EYE: Vec3 = Vec3::new(0.0, 7.0, 9.0);

/// The sun of `water-fields` (towards it): low ahead, placed so that its
/// mirror image in the glint pool's surface falls on that pool's middle as
/// seen from [`FIELDS_EYE`].
fn fields_sun() -> Vec3 {
    let h = FIELDS_EYE.y - LEVEL;
    let out = GLINT_POOL - Vec2::new(FIELDS_EYE.x, FIELDS_EYE.z);
    Vec3::new(out.x, h, out.y).normalize()
}

/// `water-fields`: four pools on a sand floor, one per way og.Water's
/// surface can be drawn, under one low sun ahead.
/// - Front left, `Water.mesh`: the water drawn over a 2 m stream's mesh
///   across the pool instead of its rectangle; sand either side of it.
/// - Front right, `Water.normal_map` with `normal_scale` and `flow`: three.js
///   Water2's two sliding layers of a ripple map, no sun highlight.
/// - Back left, `Water.f0` 0.3 and `reflection_bias` 0.1: dark, opaque,
///   still water mirroring the sky strongly even looking down into it.
/// - Back right, `Water.glint` 2: three.js Water.js's body (`deep` its
///   water colour), the light's mirror image a bright glint in its middle.
///   The sky's own sun disk is set high behind the camera so the glint is
///   the light's image, not the disk's reflection.
pub fn fields(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    let sun = fields_sun();
    sky(scene, sun, 3.0);
    scene.lighting.environment.sky.sun_direction = Vec3::new(0.2, 0.8, 0.6);
    plain_ground(scene, 60.0, Vec3::new(0.62, 0.5, 0.32));
    let at = |p: Vec2| Mat4::from_translation(Vec3::new(p.x, LEVEL, p.y));
    let pool = Water {
        size: Vec2::splat(2.0 * HALF),
        segments: 1,
        foam_width: 0.0,
        ..Default::default()
    };
    let stream = scene.add_mesh(strip(-HALF, HALF, -1.0, 1.0, 24));
    scene.world.water.push(Water {
        transform: at(MESH_POOL),
        mesh: Some(stream),
        ..pool.clone()
    });
    let map = ripple_map(scene);
    scene.world.water.push(Water {
        transform: at(RIPPLE_POOL),
        wave_strength: 1.0,
        normal_map: Some(map),
        normal_scale: 0.25,
        flow: Vec2::new(0.2, 0.0),
        ..pool.clone()
    });
    scene.world.water.push(Water {
        transform: at(FRESNEL_POOL),
        wave_strength: 0.0,
        deep: Vec3::new(0.01, 0.03, 0.04),
        opacity: 1.0,
        depth_fade: 0.5,
        f0: 0.3,
        reflection_bias: 0.1,
        ..pool.clone()
    });
    scene.world.water.push(Water {
        transform: at(GLINT_POOL),
        wave_strength: 0.0,
        opacity: 1.0,
        glint: 2.0,
        ..pool
    });
    scene.frame.camera = Camera {
        position: FIELDS_EYE,
        target: Vec3::new(0.0, 0.0, -3.0),
        ..Default::default()
    };
    // The ripple pool's flow half a second in.
    scene.frame.tick = 30;
    Ok(())
}

/// The planar-reflection hook: the frame's planar reflection at the
/// fragment (alpha 1 when there is one), or magenta where there is none.
fn planar_hook_shader() -> MaterialShader {
    MaterialShader {
        name: "planar".into(),
        code: "fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {
  let r = planar_reflection(h.world, vec2<f32>(0.0));
  return vec4<f32>(select(vec3<f32>(1.0, 0.0, 1.0), r.rgb, r.a > 0.5), 1.0);
}
"
        .into(),
        params: Vec::new(),
        mode: Default::default(),
    }
}

/// The two pools' centres (their water's height in y), and the emissive
/// slabs standing behind each.
const POOL_A: Vec3 = Vec3::new(-3.5, 0.3, -2.0);
const POOL_B: Vec3 = Vec3::new(3.5, 1.5, -2.0);
const SLAB_A: Vec3 = Vec3::new(-3.5, 1.5, -7.5);
const SLAB_B: Vec3 = Vec3::new(3.5, 3.0, -7.5);

/// `water-planar-two`: `RenderDesc::planar_reflections` 2, the second planar
/// reflection slot (`og_render::planar_slot`), and the `planar_reflection`
/// material hook, which reads the first. Two still pools side by side at
/// different heights (0.3 and 1.5 m), each with a planar reflection, a red
/// slab standing behind pool A (left) and a blue one behind B (right): each
/// pool mirrors its own slab in its own plane. On pool A's far half lies a
/// 2.5 m unlit card whose material shader draws the planar reflection the
/// material hooks read (slot 0, pool A's): the red slab's mirror image
/// continues across it unbroken, with no water over it (magenta would mean
/// no reflection reached the shader).
pub fn planar_two(g: &mut GfxScene) -> Result<(), String> {
    g.desc.planar_reflections = 2;
    let scene = &mut g.scene;
    sky(scene, Vec3::new(0.3, 0.8, 0.4), 3.0);
    plain_ground(scene, 60.0, Vec3::new(0.3, 0.28, 0.22));
    for c in [POOL_A, POOL_B] {
        scene.world.water.push(Water {
            transform: Mat4::from_translation(c),
            size: Vec2::new(6.0, 8.0),
            segments: 1,
            foam_width: 0.0,
            wave_strength: 0.0,
            depth_fade: 0.5,
            opacity: 1.0,
            planar_reflection: 0.5,
            ..Default::default()
        });
    }
    // Pool B's basin: a block under its water.
    let basin = scene.add_mesh(shapes::cuboid(Vec3::new(6.0, 1.0, 8.0)));
    let stone = scene.add_standard_material(StandardMaterial {
        color: Vec3::splat(0.4),
        roughness: 0.9,
        ..Default::default()
    });
    scene.add_instance(
        basin,
        stone,
        Mat4::from_translation(Vec3::new(POOL_B.x, 0.5, POOL_B.z)),
    );
    let slab = scene.add_mesh(shapes::cuboid(Vec3::new(4.0, 2.0, 0.5)));
    for (at, rgb) in [
        (SLAB_A, Vec3::new(4.0, 0.0, 0.0)),
        (SLAB_B, Vec3::new(0.0, 0.0, 4.0)),
    ] {
        let m = scene.add_standard_material(StandardMaterial {
            color: Vec3::ZERO,
            emissive: rgb,
            ..Default::default()
        });
        scene.add_instance(slab, m, Mat4::from_translation(at));
    }
    let shader = scene.add_shader(planar_hook_shader());
    let reads = scene.add_standard_material(StandardMaterial {
        unlit: 1,
        ..Default::default()
    });
    scene.set_material_shader(reads, Some(shader));
    let card = scene.add_mesh(shapes::plane(2.5, 1.0));
    scene.add_instance(
        card,
        reads,
        Mat4::from_translation(Vec3::new(POOL_A.x, POOL_A.y + 0.02, -4.2)),
    );
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 6.0, 6.0),
        target: Vec3::new(0.0, 0.5, -2.0),
        ..Default::default()
    };
    Ok(())
}
