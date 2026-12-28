//! Pools: the default og.Water alone (`water-default`), water's media and
//! forms side by side, four pools in one frame (`water-fields`), and two
//! planar reflections at once with a material shader reading the first
//! (`water-planar-two`).
//!
//! `water-default` sets nothing on its body: `WaterBody::default()`.
//! `water-fields`' pools are og-runtime's for og.Water and og.Lake at
//! their defaults (`super::forms`) but for what each shows: its medium
//! (og.Water.medium `glacial`, `murky`), its outline (og.Lake.geometry) or
//! an og.WaterSurface field. `water-planar-two`'s pools set
//! og.Water.reflection `planar` (the subject) and og.Lake.exposure 0: the
//! test reads the mirror image across the hook's card, which waves would
//! break.

use super::forms;
use crate::registry::GfxScene;
use crate::stage::ground::terrain;
use crate::stage::light::{physical_light, physical_light_under};
use glam::{Mat4, Vec2, Vec3};
use og_render::{
    Camera, LakeForm, LakeOutline, MaterialShader, MeshData, PhysicalAtmosphere, RenderScene,
    StandardMaterial, Vertex, WaterBody, WaterForm, WaterMedium, WaterReflection, shapes,
};
use std::sync::Arc;

/// The pools' basins: their radius at the rim (m), the rim's height over
/// the water and their depth under it at the middle (m).
const BASIN: f32 = 3.6;
const RIM: f32 = 0.3;
const DEEP: f32 = 3.0;
/// Where each pool lies (xz): front left, front right, back left, back
/// right.
const POOLS: [Vec2; 4] = [
    Vec2::new(-5.0, -1.0),
    Vec2::new(5.0, -1.0),
    Vec2::new(-5.0, -11.0),
    Vec2::new(5.0, -11.0),
];
/// The ground's extent (m) and samples a side (25 cm apart).
const GROUND: f32 = 48.0;
const GROUND_SAMPLES: u32 = 193;

/// The ground's height at (x, z): level at [`RIM`] over the water (y = 0)
/// but for a basin of `radius` round each of `pools`, falling smoothly
/// from its rim to [`DEEP`] under the water at its middle (its waterline
/// some 0.84 of the way out).
fn ground(pools: &[Vec2], radius: f32, x: f32, z: f32) -> f32 {
    pools.iter().fold(RIM, |h, c| {
        let t = (Vec2::new(x, z) - *c).length() / radius;
        let bowl = if t < 1.0 {
            RIM - (RIM + DEEP) * (1.0 - t * t).powi(2)
        } else {
            RIM
        };
        h.min(bowl)
    })
}

/// The ground with `pools`' basins of `radius` as a sandy terrain.
fn basins(scene: &mut RenderScene, pools: &[Vec2], radius: f32) {
    use og_render::{Terrain, TerrainControl, TerrainData};
    let n = GROUND_SAMPLES;
    let cell = GROUND / (n - 1) as f32;
    let heights: Vec<f32> = (0..n * n)
        .map(|i| {
            ground(
                pools,
                radius,
                -GROUND * 0.5 + (i % n) as f32 * cell,
                -GROUND * 0.5 + (i / n) as f32 * cell,
            )
        })
        .collect();
    let handle = scene.add_terrain(TerrainData {
        size: Vec2::splat(GROUND),
        columns: n,
        rows: n,
        heights: Arc::from(heights),
        // Sand (blue) with rock (green) left to its slope rule.
        control: Some(TerrainControl {
            width: 2,
            height: 2,
            rgba: Arc::from([0u8, 255, 255, 0].repeat(4)),
            tracks: false,
        }),
        holes: None,
        halo: None,
        start: [0, 0],
    });
    let layers = crate::stage::island::island_layers(scene);
    scene.world.terrains.push(Terrain {
        layers,
        height_blend: 0.6,
        ..Terrain::new(handle)
    });
}

/// A disc of `radius` about the origin at height 0, facing up: `n`
/// triangles round its middle.
fn disc(radius: f32, n: u32) -> MeshData {
    let mut m = MeshData::default();
    let vertex = |x: f32, z: f32| Vertex {
        position: [x, 0.0, z],
        normal: [0.0, 1.0, 0.0],
        uv: [x, z],
        color: [1.0; 4],
        tangent: [1.0, 0.0, 0.0, 1.0],
    };
    m.vertices.push(vertex(0.0, 0.0));
    for i in 0..n {
        let a = i as f32 * std::f32::consts::TAU / n as f32;
        m.vertices.push(vertex(a.cos() * radius, a.sin() * radius));
    }
    for i in 0..n {
        // Counter-clockwise seen from above.
        m.indices.extend([0, 1 + (i + 1) % n, 1 + i]);
    }
    m
}

/// A lake over `mesh` (its outline) at `at`: og.Lake.geometry, the field
/// og-runtime makes of the mesh's triangles placed in the world.
fn outlined(scene: &mut RenderScene, at: Vec3, mesh: MeshData) -> WaterBody {
    let placed = Mat4::from_translation(at);
    let p = |i: u32| placed.transform_point3(Vec3::from(mesh.vertices[i as usize].position));
    let field = og_env::WaterMesh::new(
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| [p(t[0]), p(t[1]), p(t[2])]),
    )
    .expect("an outline");
    let handle = scene.add_mesh(mesh);
    WaterBody {
        transform: placed,
        form: WaterForm::Lake(LakeForm {
            outline: LakeOutline::Mesh {
                mesh: handle,
                field: Arc::new(field),
            },
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// `water-default`: og.Water alone, every field its default
/// (`WaterBody::default()`: the default og.Lake, 16 m square, the lake
/// medium, open to the wind at 0.6 under no og.Wind), in a basin 3 m deep
/// in a sandy ground under the afternoon sun, seen from its shore.
pub fn default(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    physical_light(scene, 15.0, PhysicalAtmosphere::EARTH);
    // The basin's rim just outside the square's corners' reach along its
    // sides: the ground closes over the square's corners.
    basins(scene, &[Vec2::ZERO], 9.0);
    scene.world.water.push(WaterBody::default());
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 4.0, 13.0),
        target: Vec3::new(0.0, -0.5, -2.0),
        ..Default::default()
    };
    scene.frame.tick = 90;
    scene.frame.tick_rate = 60.0;
    Ok(())
}

/// `water-fields`: four pools 3 m deep in a sandy ground, one per medium
/// or form, under the afternoon sun:
/// - Front left: a lake over its outline mesh (og.Lake.geometry, a disc
///   over the basin), the lake medium: clear, green-brown where deep.
/// - Front right: og.Water.medium `glacial`: rock flour scattering it a
///   milky turquoise, the bed lost within a metre or two.
/// - Back left: `murky`: a swamp's dark green, opaque within a metre.
/// - Back right: the lake medium with an og.WaterSurface field displacing
///   it (three drops' rings).
pub fn fields(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    physical_light(scene, 15.0, PhysicalAtmosphere::EARTH);
    basins(scene, &POOLS, BASIN);
    let at = |p: Vec2| Vec3::new(p.x, 0.0, p.y);
    let square = Vec2::splat(2.0 * BASIN);
    let outline = outlined(scene, at(POOLS[0]), disc(BASIN, 48));
    scene.world.water.push(outline);
    for (pool, medium) in [
        (POOLS[1], WaterMedium::Glacial),
        (POOLS[2], WaterMedium::Murky),
    ] {
        scene.world.water.push(WaterBody {
            optics: medium.optics(),
            ..forms::lake(at(pool), square)
        });
    }
    scene.world.water.push(WaterBody {
        heights: Some(super::heights::ripples(64, 2.0 * BASIN)),
        ..forms::lake(at(POOLS[3]), square)
    });
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 10.0, 10.0),
        target: Vec3::new(0.0, -1.0, -6.0),
        ..Default::default()
    };
    // The waves 1.5 s in.
    scene.frame.tick = 90;
    scene.frame.tick_rate = 60.0;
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
    physical_light_under(scene, Vec3::new(0.3, 0.8, 0.4));
    terrain(scene, 60.0);
    for c in [POOL_A, POOL_B] {
        let mut pool = forms::lake(c, Vec2::new(6.0, 8.0));
        pool.reflection = WaterReflection::Planar;
        if let WaterForm::Lake(lake) = &mut pool.form {
            lake.exposure = 0.0;
        }
        scene.world.water.push(pool);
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
