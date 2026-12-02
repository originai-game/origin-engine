//! The sun's shadows in the shrine court under a low sun: soft shadows
//! (PCSS) with cascade blending, per-instance shadow flags, and the two
//! other ways a game can draw them (hard, and one box instead of the
//! cascades).

use crate::registry::GfxScene;
use crate::shadow_scenes::court;
use crate::sky_scenes::physical_light_under;
use crate::stage::kit;
use glam::{Mat4, Vec3};
use og_render::{Camera, Material, RenderScene, shapes};

/// Where the camera stands and looks: above the court's front, down over
/// it.
const EYE: Vec3 = Vec3::new(1.5, 4.8, 13.5);
const LOOK_AT: Vec3 = Vec3::new(1.0, 0.8, -0.5);

/// `shadows-sun`: the shrine court in the late afternoon, the sun 16° up
/// on the right, and two things the sun's shadows do in one frame.
///
/// - Soft shadows: a vermilion torii at the front right, turned to face
///   the sun, throws its posts' shadows 15 m across the court to the left,
///   sharp at each post's foot and widening and softening along their
///   length (the PCSS penumbra growing with the distance to the caster,
///   the cascade blend hiding the seams on the way). The granite bench on
///   the left and the stone ball on its plinth keep tight contact shadows.
/// - Per-instance flags (`Instance::cast_shadows`, `receive_shadows`:
///   og.Mesh's castShadow and receiveShadow): of the two stone lanterns
///   in front, between the posts' shadows, the left one casts and the
///   right one casts nothing. Behind them a 3.2 m coped rubble wall
///   throws its shadow over a row of four: a block and a lantern that
///   receive it (dark), then a block and a lantern that do not, lit as if
///   the wall were not there while still casting on the flags.
///
/// The sun's softness (0.03, six times the real sun's) and cascade blend
/// (0.2) are wider than the defaults: their effect is the subject.
fn sun_scene() -> RenderScene {
    let mut scene = RenderScene::new();
    let rubble = court(&mut scene);
    // The torii, its lintel square to the sun.
    kit::prop(&mut scene, "torii").place(&mut scene, Vec3::new(6.5, 0.0, 4.0), 1.23, 4.2);
    kit::prop(&mut scene, "stone_bench").place(&mut scene, Vec3::new(-4.5, 0.0, 3.5), 0.15, 0.48);
    let stone = scene.add_material(Material {
        base_color: [0.5, 0.45, 0.38, 1.0],
        roughness: 0.8,
        ..Default::default()
    });
    let plinth = scene.add_mesh(kit::block(
        Vec3::new(-6.1, 0.0, -0.3),
        Vec3::new(-4.9, 0.45, 0.9),
        1.0,
    ));
    scene.add_instance(plinth, rubble, Mat4::IDENTITY);
    let ball = scene.add_mesh(shapes::sphere(48, 32));
    // shapes::sphere is 1 m across: a ball 1 m across on the plinth.
    scene.add_instance(
        ball,
        stone,
        Mat4::from_translation(Vec3::new(-5.5, 0.95, 0.3)),
    );
    // The flags: two lanterns in front, the wall and the row behind it.
    let lantern = kit::prop(&mut scene, "toro");
    let model = |scene: &mut RenderScene, x: f32, z: f32, yaw: f32| {
        let first = scene.objects.instances.len();
        lantern.place(scene, Vec3::new(x, 0.0, z), yaw, 1.9);
        first..scene.objects.instances.len()
    };
    model(&mut scene, -1.6, 1.2, 0.4);
    let no_cast = model(&mut scene, 1.6, 1.2, -0.4);
    let slab = scene.add_mesh(kit::block(
        Vec3::new(3.35, 0.0, -6.2),
        Vec3::new(3.85, 3.2, -0.2),
        2.4,
    ));
    scene.add_instance(slab, rubble, Mat4::IDENTITY);
    // Its coping: dark weathered planks overhanging both faces.
    let planks = kit::surface_tinted(&mut scene, "planks", [0.42, 0.36, 0.3]);
    let coping = scene.add_mesh(kit::block(
        Vec3::new(3.2, 3.2, -6.35),
        Vec3::new(4.0, 3.38, -0.05),
        1.2,
    ));
    scene.add_instance(coping, planks, Mat4::IDENTITY);
    let granite = kit::surface_tinted(&mut scene, "stone", [0.62, 0.6, 0.58]);
    let cube = scene.add_mesh(kit::block(
        Vec3::new(-0.4, 0.0, -0.4),
        Vec3::new(0.4, 0.8, 0.4),
        1.0,
    ));
    let block = |scene: &mut RenderScene, x: f32| {
        let first = scene.objects.instances.len();
        scene.add_instance(
            cube,
            granite,
            Mat4::from_translation(Vec3::new(x, 0.0, -3.0)) * Mat4::from_rotation_y(0.35),
        );
        first..scene.objects.instances.len()
    };
    block(&mut scene, 2.6);
    model(&mut scene, 1.6, -3.0, 0.2);
    let no_receive = block(&mut scene, 0.6).chain(model(&mut scene, -0.4, -3.0, 0.2));
    for i in no_cast {
        scene.objects.instances[i].cast_shadows = false;
    }
    for i in no_receive {
        scene.objects.instances[i].receive_shadows = false;
    }
    // The sun 16° up from the right: the wall's shadow covers the row to
    // the lanterns' tops.
    physical_light_under(&mut scene, Vec3::new(0.85, 0.26, 0.3));
    let light = &mut scene.lighting.light;
    light.max_shadow_distance = 60.0;
    light.shadow_softness = 0.03;
    light.cascade_blend = 0.2;
    scene.frame.camera = Camera {
        position: EYE,
        target: LOOK_AT,
        far: 2500.0,
        ..Default::default()
    };
    scene
}

pub(super) fn sun(g: &mut GfxScene) -> Result<(), String> {
    g.scene = sun_scene();
    Ok(())
}

/// `shadows-sun@hard`: hard shadows (softness 0: the one-texel PCF edge
/// instead of PCSS) with no cascade blend.
pub(super) fn hard(g: &mut GfxScene) -> Result<(), String> {
    let light = &mut g.scene.lighting.light;
    light.shadow_softness = 0.0;
    light.cascade_blend = 0.0;
    Ok(())
}

/// `shadows-sun@box`: one shadow map over a fixed box instead of the
/// cascades (the cheap tier's sun, and what a three.js game fitting its
/// light's shadow camera to a walker draws), a box reaching 4 m either
/// way across the light, centred on the court's flags 14 m ahead of the
/// camera: inside it the lanterns', the row's and the wall's shadows are
/// drawn; past it (the posts' far reaches, the bench and the ball) the
/// flags are lit.
pub(super) fn shadow_box(g: &mut GfxScene) -> Result<(), String> {
    let light = &mut g.scene.lighting.light;
    light.shadow_box = 4.0;
    light.shadow_focus = 14.0;
    light.shadow_focus_drop = EYE.y;
    Ok(())
}
