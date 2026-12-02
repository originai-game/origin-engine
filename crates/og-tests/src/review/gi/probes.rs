//! Probe GI alone: the sky's occlusion under a lean-to.

use crate::registry::GfxScene;
use crate::stage::kit;
use glam::{Mat4, Vec2, Vec3};
use og_render::{Camera, DirectionalLight, RenderScene};

/// The probe GI (`gi_probes.rs`) without the screen-space GI
/// (`look.post.gi` None), so the probes are read along GTAO's bent
/// normals (`fs_gtao_bent`): the path a game takes with SSGI off. A
/// farm's lean-to with no sun: a plank roof on rafters over a rubble back
/// wall and an ochre-plastered left wall, open to the yard in front and on
/// the right, its stores inside (crates and barrels in the back left
/// corner, boards leant on the back wall, a boulder), the yard's setts,
/// the meadow, pines and a watchtower beyond. The sky is all the light,
/// so what the roof and walls hide of it is what the probes' sky
/// occlusion shows and the environment's light alone does not: the floor
/// under the roof dark, darkest in the back left corner, the open yard as
/// bright as without; GTAO darkens the wall-floor joins and the stores'
/// feet. 32 frames: the probes' estimators settle.
pub(super) fn gi_probes(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let setts = kit::surface_tinted(&mut scene, "cobbles", [0.95, 0.92, 0.86]);
    let yard = scene.add_mesh(kit::slab(Vec2::splat(-12.0), Vec2::splat(12.0), 0.0, 2.0));
    scene.add_instance(yard, setts, Mat4::IDENTITY);
    let grass = kit::surface_tinted(&mut scene, "grass", [0.86, 1.0, 0.72]);
    for (min, max) in [
        (Vec2::new(-260.0, -260.0), Vec2::new(-12.0, 260.0)),
        (Vec2::new(12.0, -260.0), Vec2::new(260.0, 260.0)),
        (Vec2::new(-12.0, -260.0), Vec2::new(12.0, -12.0)),
        (Vec2::new(-12.0, 12.0), Vec2::new(12.0, 260.0)),
    ] {
        let m = scene.add_mesh(kit::slab(min, max, -0.01, 7.0));
        scene.add_instance(m, grass, Mat4::IDENTITY);
    }
    kit::hills(&mut scene, None);
    let stone = kit::surface_tinted(&mut scene, "stone", [0.95, 0.9, 0.84]);
    let ochre = kit::surface_tinted(&mut scene, "stone", [1.25, 0.85, 0.45]);
    let planks = kit::surface_tinted(&mut scene, "planks", [0.85, 0.75, 0.65]);
    let block = |s: &mut RenderScene, m, min: Vec3, max: Vec3| {
        let mesh = s.add_mesh(kit::block(min, max, 1.6));
        s.add_instance(mesh, m, Mat4::IDENTITY);
    };
    // Roof, back wall, left wall: the porch's slabs, the roof on rafters.
    block(
        &mut scene,
        planks,
        Vec3::new(-3.2, 3.0, -3.2),
        Vec3::new(3.2, 3.2, 2.2),
    );
    for x in [-2.4f32, -0.8, 0.8, 2.4] {
        block(
            &mut scene,
            planks,
            Vec3::new(x - 0.08, 2.84, -3.0),
            Vec3::new(x + 0.08, 3.0, 2.2),
        );
    }
    block(
        &mut scene,
        planks,
        Vec3::new(-3.2, 2.84, 1.95),
        Vec3::new(3.2, 3.0, 2.15),
    );
    block(
        &mut scene,
        stone,
        Vec3::new(-3.2, 0.0, -3.2),
        Vec3::new(3.2, 3.0, -3.0),
    );
    block(
        &mut scene,
        ochre,
        Vec3::new(-3.2, 0.0, -3.0),
        Vec3::new(-3.0, 3.0, 2.2),
    );
    // A post holding the roof's open corner.
    block(
        &mut scene,
        planks,
        Vec3::new(2.95, 0.0, 1.95),
        Vec3::new(3.15, 2.84, 2.15),
    );
    // The stores: crates and barrels in the back left corner, boards
    // leant on the back wall, a boulder where the sphere lay.
    let crate_ = kit::prop(&mut scene, "crate");
    crate_.place(&mut scene, Vec3::new(-2.4, 0.0, -2.4), 0.1, 0.7);
    crate_.place(&mut scene, Vec3::new(-2.35, 0.7, -2.45), -0.15, 0.65);
    crate_.place(&mut scene, Vec3::new(-2.5, 0.0, -1.3), 0.5, 0.6);
    let barrel = kit::prop(&mut scene, "winebarrel");
    barrel.place(&mut scene, Vec3::new(-1.3, 0.0, -2.5), 0.4, 1.0);
    barrel.place(&mut scene, Vec3::new(-0.4, 0.0, -2.55), 1.6, 1.0);
    let board = scene.add_mesh(kit::block(
        Vec3::new(-0.15, 0.0, -0.025),
        Vec3::new(0.15, 2.6, 0.025),
        1.2,
    ));
    for (x, turn) in [(0.7f32, 0.03f32), (1.05, -0.04), (1.4, 0.02)] {
        scene.add_instance(
            board,
            planks,
            Mat4::from_translation(Vec3::new(x, 0.0, -2.75))
                * Mat4::from_rotation_y(turn)
                * Mat4::from_rotation_x(-0.18),
        );
    }
    kit::boulder(&mut scene).place(&mut scene, Vec3::new(1.2, -0.1, -1.2), 0.9, 0.9);
    // The farm's pines past the yard, its watchtower on the hill.
    let pine = kit::prop(&mut scene, "pine");
    for (x, z, h) in [
        (-9.0f32, -10.0f32, 10.0f32),
        (-4.5, -13.0, 12.0),
        (6.0, -11.0, 11.0),
        (10.5, -7.0, 9.5),
        (14.0, -14.0, 12.5),
    ] {
        pine.place(&mut scene, Vec3::new(x, 0.0, z), x * 0.4, h);
    }
    kit::prop(&mut scene, "watchtower").place(&mut scene, Vec3::new(30.0, 0.0, -60.0), 1.2, 18.0);
    // No sun: the sky's light alone.
    scene.lighting.light = DirectionalLight {
        intensity: 0.0,
        ..Default::default()
    };
    scene.look.post.gi = None;
    // The bent normals are GTAO's, and the renderer takes them only from
    // an AO that names it (`AoMethod::Auto`, which draws GTAO, does not).
    scene.look.post.ao = Some(og_render::AmbientOcclusion {
        method: og_render::AoMethod::Gtao,
        ..Default::default()
    });
    // From the yard, under the roof's edge, into the lean-to.
    scene.frame.camera = Camera {
        position: Vec3::new(1.6, 1.6, 6.2),
        target: Vec3::new(-0.4, 0.8, -1.2),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    g.frames = 32;
    Ok(())
}
