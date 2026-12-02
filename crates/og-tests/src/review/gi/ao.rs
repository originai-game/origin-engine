//! Ambient occlusion: GTAO and SSAO in a yard's corner, the screen AO
//! over water.

use crate::registry::GfxScene;
use crate::stage::kit;
use glam::{Mat4, Vec2, Vec3};
use og_render::{AmbientOcclusion, AoMethod, Camera, Material, RenderScene, Water};

/// Ambient occlusion (the default method, GTAO), its occlusion on the
/// direct and local light too (`AmbientOcclusion::direct` 1): a corner of
/// a limewashed yard on an afternoon, the sun behind the back wall, whose
/// shadow falls over the corner, where the sky's light is all there is.
/// Crates stacked against the buttress and along the left wall, oak
/// barrels in the angle of the stone steps up to the door, two boards
/// leant on the back wall, a boulder against the left wall and a broken
/// column stump on the setts: the darkening in the corner, under the
/// stacks, in the steps' angle and where the column meets the setts is the
/// occlusion. The setts are pale limestone of an even colour (their own
/// relief and roughness), so it is not the stones' mottle.
pub(super) fn gi_ao(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let [_, setts_normal, setts_orm] = kit::surface_textures(&mut scene, "cobbles");
    let flags = scene.add_material(Material {
        base_color: [0.4, 0.37, 0.32, 1.0],
        normal_texture: Some(setts_normal),
        metallic_roughness_texture: Some(setts_orm),
        roughness: 1.0,
        ..Default::default()
    });
    let yard = scene.add_mesh(kit::slab(Vec2::splat(-40.0), Vec2::splat(40.0), 0.0, 2.0));
    scene.add_instance(yard, flags, Mat4::IDENTITY);
    let grass = kit::surface_tinted(&mut scene, "grass", [0.86, 1.0, 0.72]);
    for (min, max) in [
        (Vec2::new(-260.0, -260.0), Vec2::new(-40.0, 260.0)),
        (Vec2::new(40.0, -260.0), Vec2::new(260.0, 260.0)),
        (Vec2::new(-40.0, -260.0), Vec2::new(40.0, -40.0)),
        (Vec2::new(-40.0, 40.0), Vec2::new(40.0, 260.0)),
    ] {
        let m = scene.add_mesh(kit::slab(min, max, 0.0, 7.0));
        scene.add_instance(m, grass, Mat4::IDENTITY);
    }
    kit::hills(&mut scene, None);
    let stone = kit::surface_tinted(&mut scene, "stone", [0.95, 0.9, 0.84]);
    let limewash = kit::plaster(&mut scene, [0.5, 0.47, 0.41]);
    let block = |s: &mut RenderScene, min: Vec3, max: Vec3, material| {
        let m = s.add_mesh(kit::block(min, max, 2.4));
        s.add_instance(m, material, Mat4::IDENTITY);
    };
    // A corner of a limewashed yard: the back wall and the left wall, a
    // buttress where they meet, a stone coping along their tops.
    block(
        &mut scene,
        Vec3::new(-4.0, 0.0, -3.2),
        Vec3::new(4.5, 4.0, -2.8),
        limewash,
    );
    block(
        &mut scene,
        Vec3::new(-4.0, 0.0, -2.8),
        Vec3::new(-3.6, 4.0, 1.4),
        limewash,
    );
    block(
        &mut scene,
        Vec3::new(-4.1, 4.0, -3.3),
        Vec3::new(4.6, 4.18, -2.7),
        stone,
    );
    block(
        &mut scene,
        Vec3::new(-3.6, 0.0, -2.8),
        Vec3::new(-3.0, 1.6, -2.2),
        limewash,
    );
    // Stone steps up to a door in the back wall, on the right.
    for i in 0..4 {
        let h = 0.25 * (4 - i) as f32;
        let z = -2.8 + 0.4 * i as f32;
        block(
            &mut scene,
            Vec3::new(1.2, 0.0, z),
            Vec3::new(3.2, h, z + 0.4),
            stone,
        );
    }
    let door = kit::surface_tinted(&mut scene, "planks", [0.7, 0.6, 0.5]);
    let leaf = scene.add_mesh(kit::block(
        Vec3::new(1.6, 1.0, -2.84),
        Vec3::new(2.8, 2.9, -2.76),
        1.2,
    ));
    scene.add_instance(leaf, door, Mat4::IDENTITY);
    // The yard's clutter pushed tight into the walls and their creases:
    // crates stacked against the buttress, one along the left wall,
    // barrels in the angle of the steps, a boulder against the left wall,
    // a broken column lying on the setts.
    let crate_ = kit::prop(&mut scene, "crate");
    crate_.place(&mut scene, Vec3::new(-2.25, 0.0, -2.4), 0.0, 0.8);
    crate_.place(&mut scene, Vec3::new(-2.2, 0.8, -2.42), -0.08, 0.8);
    crate_.place(
        &mut scene,
        Vec3::new(-3.28, 0.0, -0.9),
        std::f32::consts::FRAC_PI_2,
        0.65,
    );
    crate_.place(&mut scene, Vec3::new(-1.2, 0.0, -2.48), 0.05, 0.6);
    let barrel = kit::prop(&mut scene, "winebarrel");
    barrel.place(&mut scene, Vec3::new(0.15, 0.0, -2.42), 0.4, 1.05);
    barrel.place(&mut scene, Vec3::new(0.84, 0.0, -2.42), 1.7, 1.05);
    barrel.place(&mut scene, Vec3::new(0.5, 1.05, -2.45), 0.9, 1.05);
    // Two boards leant on the back wall, a broken column stump by the steps.
    let board = scene.add_mesh(kit::block(
        Vec3::new(-0.16, 0.0, -0.025),
        Vec3::new(0.16, 2.7, 0.025),
        1.2,
    ));
    for (x, turn) in [(-0.6, 0.04), (-0.3, -0.03)] {
        scene.add_instance(
            board,
            door,
            Mat4::from_translation(Vec3::new(x, 0.0, -2.3))
                * Mat4::from_rotation_y(turn)
                * Mat4::from_rotation_x(-0.2),
        );
    }
    kit::prop(&mut scene, "column_broken").place(&mut scene, Vec3::new(0.6, 0.0, 0.2), 0.8, 1.3);
    kit::boulder(&mut scene).place(&mut scene, Vec3::new(-3.0, -0.15, 0.9), 2.0, 0.8);
    // The sun behind the back wall: its shadow covers the corner.
    crate::sky_scenes::physical_light_under(&mut scene, Vec3::new(0.5, 0.75, -0.45));
    scene.look.post.ao = Some(AmbientOcclusion {
        direct: 1.0,
        ..Default::default()
    });
    scene.frame.camera = Camera {
        position: Vec3::new(1.0, 1.75, 3.4),
        target: Vec3::new(-0.7, 0.75, -1.7),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

/// `gi-ao` by SSAO (`AoMethod::Ssao`) instead of GTAO.
pub(super) fn ssao(g: &mut GfxScene) -> Result<(), String> {
    if let Some(ao) = &mut g.scene.look.post.ao {
        ao.method = AoMethod::Ssao;
    }
    Ok(())
}

/// The cistern's water level and the post standing in it (on the bed at
/// y 0).
const POOL_LEVEL: f32 = 1.0;
const POOL_POST: Vec3 = Vec3::new(0.0, 1.5, 0.0);
/// A 0.5 m block on the cistern's bed, 0.5 m under the water.
const POOL_BLOCK: Vec3 = Vec3::new(1.6, 0.25, 0.0);

/// The screen AO (`AoMethod::Screen`: the post SSAO from depth alone, no
/// normals) with water written into the prepass depth it reads: a
/// flooded cistern in a ruined courtyard on a summer afternoon, a 3 m
/// column standing on its stone bed and a 0.5 m block sunk beside it, the
/// still water 1 m deep round them inside a rubble rim (flat: no waves or
/// foam, so the surface is the depth the AO reads), the yard's setts,
/// crates and a barrel above, the colonnade's remains and the town
/// behind. The occlusion lies where the column meets the water's
/// surface, not on the bed under it, and darkens the direct light too
/// (`direct` 1).
pub(super) fn gi_ao_screen(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let bed = kit::surface_tinted(&mut scene, "stone", [0.7, 0.66, 0.6]);
    let floor = scene.add_mesh(kit::slab(Vec2::splat(-4.0), Vec2::splat(4.0), 0.0, 2.0));
    scene.add_instance(floor, bed, Mat4::IDENTITY);
    // The rim: four rubble walls from the bed to the yard, 1.4 m high.
    let stone = kit::surface_tinted(&mut scene, "stone", [0.95, 0.9, 0.84]);
    for (min, max) in [
        (Vec3::new(-4.6, 0.0, -4.6), Vec3::new(4.6, 1.4, -4.0)),
        (Vec3::new(-4.6, 0.0, 4.0), Vec3::new(4.6, 1.4, 4.6)),
        (Vec3::new(-4.6, 0.0, -4.0), Vec3::new(-4.0, 1.4, 4.0)),
        (Vec3::new(4.0, 0.0, -4.0), Vec3::new(4.6, 1.4, 4.0)),
    ] {
        let m = scene.add_mesh(kit::block(min, max, 2.4));
        scene.add_instance(m, stone, Mat4::IDENTITY);
    }
    // The yard round it, cobbled, and the country beyond.
    let setts = kit::surface_tinted(&mut scene, "cobbles", [0.9, 0.88, 0.84]);
    for (min, max) in [
        (Vec2::new(-30.0, -30.0), Vec2::new(30.0, -4.6)),
        (Vec2::new(-30.0, 4.6), Vec2::new(30.0, 30.0)),
        (Vec2::new(-30.0, -4.6), Vec2::new(-4.6, 4.6)),
        (Vec2::new(4.6, -4.6), Vec2::new(30.0, 4.6)),
    ] {
        let m = scene.add_mesh(kit::slab(min, max, 1.4, 2.0));
        scene.add_instance(m, setts, Mat4::IDENTITY);
    }
    let grass = kit::surface_tinted(&mut scene, "grass", [0.86, 1.0, 0.72]);
    for (min, max) in [
        (Vec2::new(-260.0, -260.0), Vec2::new(-30.0, 260.0)),
        (Vec2::new(30.0, -260.0), Vec2::new(260.0, 260.0)),
        (Vec2::new(-30.0, -260.0), Vec2::new(30.0, -30.0)),
        (Vec2::new(-30.0, 30.0), Vec2::new(30.0, 260.0)),
    ] {
        let m = scene.add_mesh(kit::slab(min, max, 1.4, 7.0));
        scene.add_instance(m, grass, Mat4::IDENTITY);
    }
    kit::hills(&mut scene, None);
    // The column standing in the water and the block sunk beside it.
    let column = kit::prop(&mut scene, "column");
    column.place(&mut scene, POOL_POST - Vec3::Y * 1.5, 0.3, 3.0);
    let block = scene.add_mesh(kit::block(
        POOL_BLOCK - Vec3::splat(0.25),
        POOL_BLOCK + Vec3::splat(0.25),
        1.0,
    ));
    scene.add_instance(block, stone, Mat4::IDENTITY);
    // The yard's clutter on the rim.
    let crate_ = kit::prop(&mut scene, "crate");
    crate_.place(&mut scene, Vec3::new(-3.2, 1.4, -5.6), 0.2, 0.8);
    crate_.place(&mut scene, Vec3::new(-2.3, 1.4, -5.5), -0.3, 0.7);
    kit::prop(&mut scene, "winebarrel").place(&mut scene, Vec3::new(-1.2, 1.4, -5.4), 0.5, 1.0);
    kit::prop(&mut scene, "column_broken").place(&mut scene, Vec3::new(2.6, 1.4, -5.6), 1.1, 1.3);
    kit::boulder(&mut scene).place(&mut scene, Vec3::new(-5.6, 1.3, -1.0), 0.7, 0.9);
    // What is left of the colonnade round the yard, and the town behind.
    for x in [-6.5, -2.2, 2.2, 6.5] {
        column.place(&mut scene, Vec3::new(x, 1.4, -8.0), 0.2 * x, 4.2);
    }
    column.place(&mut scene, Vec3::new(-6.5, 1.4, -3.0), 0.9, 4.2);
    let house = kit::prop(&mut scene, "townhouse");
    for (x, z, turn) in [
        (-12.0, -15.0, 0.0),
        (-1.0, -16.0, 0.1),
        (10.0, -15.0, -0.1),
        (-16.0, -4.0, 1.57),
    ] {
        house.place(&mut scene, Vec3::new(x, 1.4, z), turn, 9.0);
    }
    let sun = Vec3::new(0.4, 0.8, 0.6);
    crate::sky_scenes::physical_light_under(&mut scene, sun);
    scene.world.water.push(Water {
        transform: Mat4::from_translation(Vec3::new(0.0, POOL_LEVEL, 0.0)),
        size: Vec2::splat(8.0),
        segments: 1,
        foam_width: 0.0,
        wave_strength: 0.0,
        ..Default::default()
    });
    scene.look.post.ao = Some(AmbientOcclusion {
        method: AoMethod::Screen,
        direct: 1.0,
        ..Default::default()
    });
    scene.frame.camera = Camera {
        position: Vec3::new(3.0, 4.6, 6.4),
        target: Vec3::new(0.0, 1.0, -0.6),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
