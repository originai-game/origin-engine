//! `geometry-relief`: a cobbled yard before a rubble wall, a step's length
//! from the eye, their stones standing out by a height map and rough to the
//! touch by a detail normal map (material_relief.wgsl).

use super::masonry::look;
use crate::registry::{GfxScene, Variant};
use crate::stage::models::{bend_palette, skinned_cylinder};
use crate::stage::textures::texture;
use crate::stage::{kit, light};
use glam::{Mat4, Vec2, Vec3};
use og_render::{ColorSpace, MaterialHandle, RenderScene, SkinnedInstance, StandardMaterial};

pub(super) const VARIANTS: &[Variant] = &[
    Variant::look("flat", |g| yard(g, false)),
    Variant::look("wall", |g| {
        look(g, [-0.9, 0.9, -0.7], [0.5, 0.7, -2.0], 45.0)
    }),
    Variant::look("sleeves", sleeves),
];

/// The kit surface `name`; in `relief` as deep as `depth` of its tile where
/// its occlusion is darkest, with its own normal map again, finer, over it.
fn stone(scene: &mut RenderScene, name: &str, depth: f32, relief: bool) -> MaterialHandle {
    let plain = kit::surface(scene, name);
    let [_, normal, orm] = kit::surface_textures(scene, name);
    let mut m = *scene.standard_material(plain).expect("just added");
    if relief {
        m.heightMap = orm.slot();
        m.heightScale = depth;
        m.detailNormalMap = normal.slot();
        m.detailNormalScale = 0.6;
        m.detailRepeat = 7.0;
    }
    scene.add_standard_material(m)
}

pub(super) fn relief(g: &mut GfxScene) -> Result<(), String> {
    yard(g, true)
}

fn yard(g: &mut GfxScene, relief: bool) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let cobbles = stone(&mut scene, "cobbles", 0.05, relief);
    let rubble = stone(&mut scene, "stone", 0.04, relief);
    let ground = scene.add_mesh(kit::slab(Vec2::splat(-6.0), Vec2::splat(6.0), 0.0, 1.5));
    scene.add_instance(ground, cobbles, Mat4::IDENTITY);
    let (min, max) = (Vec3::new(-3.0, 0.0, -2.5), Vec3::new(3.0, 1.6, -2.0));
    let wall = scene.add_mesh(kit::block(min, max, 1.6));
    scene.add_instance(wall, rubble, Mat4::IDENTITY);
    light::afternoon(&mut scene);
    scene.lighting.light.max_shadow_distance = 20.0;
    light::fair_sky(&mut scene, 8.2);
    g.scene = scene;
    look(g, [-1.4, 0.75, 1.0], [0.2, 0.1, -1.4], 45.0)
}

/// Three bent sleeves, skinned: plain, with a weave by a detail normal map
/// alone, and the same with a sheen (the physical pipeline).
fn sleeves(g: &mut GfxScene) -> Result<(), String> {
    use std::f32::consts::TAU;
    let scene = &mut g.scene;
    // A plain weave's normals: each thread round, over and under by turns.
    let weave = scene.add_texture(texture(64, ColorSpace::Linear, |u, v| {
        let (u, v) = (u * 2.0, v * 2.0);
        let over = (u as u32 + v as u32) % 2 == 0;
        let round = |t: f32| (t.fract() * 2.0 - 1.0) * 0.8;
        let (nx, ny) = if over {
            (round(u), 0.25 * (v.fract() * TAU).cos())
        } else {
            (0.25 * (u.fract() * TAU).cos(), round(v))
        };
        let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
        [nx, ny, nz].map(|c| c * 0.5 + 0.5)
    }));
    let (mesh, skin) = skinned_cylinder(0.12, 32, 32);
    let mesh = scene.add_skinned_mesh(mesh, skin);
    for (i, (detail, sheen)) in [(false, 0.0), (true, 0.0), (true, 1.0)]
        .into_iter()
        .enumerate()
    {
        let cloth = scene.add_standard_material(StandardMaterial {
            color: Vec3::new(0.2, 0.28, 0.42),
            roughness: 0.85,
            detailNormalMap: if detail { weave.slot() } else { 0 },
            detailRepeat: 40.0,
            sheen,
            sheenColor: Vec3::splat(0.5),
            ..Default::default()
        });
        scene.objects.joint_palettes.push(bend_palette(0.2, 0.1));
        scene.objects.skinned_instances.push(SkinnedInstance::new(
            mesh,
            cloth,
            Mat4::from_translation(Vec3::new(-0.75 + 0.5 * i as f32, 0.0, -1.0))
                * Mat4::from_scale(Vec3::splat(0.5)),
            i as u32,
        ));
    }
    look(g, [-0.35, 0.75, 0.1], [-0.4, 0.6, -1.0], 45.0)
}
