//! Local lights' shadows: point and spot shadows at night, their storage
//! (cube faces or two paraboloids), and the budget of shadowed lights.

use crate::lighting_scenes::night;
use crate::registry::GfxScene;
use crate::shadow_scenes::{court, light_toro, toro};
use crate::stage::kit;
use glam::{Mat4, Vec3};
use og_render::{
    Background, Camera, Environment, LightDesc, LightKind, Material, PointShadows, RenderScene,
    shapes,
};

/// `point-spot-lights`: seven point and spot lights at night over a
/// checker ground of white pillars and brass balls, the first two
/// shadowed: a spot from up and to the left whose pillars' shadows run
/// across the ground, and a warm point light low among the balls throwing
/// a shadow from each object round it (its storage the default, cube
/// faces). The others colour the ground in pools (red, green, blue,
/// magenta, and a cyan spot from the right). Night: no sun, a faint sky.
pub(super) fn point_spot_lights(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    crate::scenes::ground(&mut scene, 30.0, 0.5, 0.7);
    let pillar = scene.add_mesh(shapes::cuboid(Vec3::new(0.6, 3.0, 0.6)));
    let sphere = scene.add_mesh(shapes::sphere(32, 24));
    let white = scene.add_material(Material {
        base_color: [0.85, 0.85, 0.85, 1.0],
        roughness: 0.5,
        ..Default::default()
    });
    let metal = scene.add_material(Material {
        base_color: [0.9, 0.8, 0.6, 1.0],
        metallic: 1.0,
        roughness: 0.3,
        ..Default::default()
    });
    for (x, z) in [
        (-3.0, -2.0),
        (2.5, -3.0),
        (0.0, 2.5),
        (-4.0, 3.0),
        (4.5, 1.5),
    ] {
        scene.add_instance(pillar, white, Mat4::from_translation(Vec3::new(x, 1.5, z)));
    }
    for (x, z) in [(-1.2, -0.5), (1.5, 0.3), (0.2, -2.0)] {
        scene.add_instance(sphere, metal, Mat4::from_translation(Vec3::new(x, 0.5, z)));
    }
    let point = |position: Vec3, color: Vec3, intensity: f32, range: f32| LightDesc {
        position,
        color,
        intensity,
        range,
        ..Default::default()
    };
    scene.lighting.lights = vec![
        LightDesc {
            kind: LightKind::Spot {
                direction: Vec3::new(0.5, -1.0, 0.2),
                angle_degrees: 35.0,
                penumbra: 0.3,
            },
            position: Vec3::new(-4.0, 6.0, -1.0),
            color: Vec3::new(1.0, 0.95, 0.85),
            intensity: 90.0,
            range: 20.0,
            radius: 0.0,
            cast_shadows: true,
            mobility: og_render::LightMobility::Movable,
        },
        LightDesc {
            cast_shadows: true,
            ..point(
                Vec3::new(0.3, 1.2, 0.0),
                Vec3::new(1.0, 0.7, 0.4),
                12.0,
                12.0,
            )
        },
        point(
            Vec3::new(-5.0, 0.8, -5.0),
            Vec3::new(1.0, 0.1, 0.1),
            8.0,
            7.0,
        ),
        point(
            Vec3::new(5.0, 0.8, -5.0),
            Vec3::new(0.1, 1.0, 0.2),
            8.0,
            7.0,
        ),
        point(Vec3::new(5.0, 0.8, 5.0), Vec3::new(0.2, 0.3, 1.0), 8.0, 7.0),
        point(
            Vec3::new(-6.0, 0.6, 5.0),
            Vec3::new(1.0, 0.5, 1.0),
            6.0,
            6.0,
        ),
        LightDesc {
            kind: LightKind::Spot {
                direction: Vec3::new(-1.0, -0.6, -0.2),
                angle_degrees: 20.0,
                penumbra: 0.6,
            },
            position: Vec3::new(8.0, 3.0, 2.0),
            color: Vec3::new(0.3, 1.0, 1.0),
            intensity: 60.0,
            range: 18.0,
            radius: 0.0,
            cast_shadows: false,
            mobility: og_render::LightMobility::Movable,
        },
    ];
    // Night: the lights are the subject, so no sun and only a faint sky.
    scene.lighting.light.intensity = 0.0;
    scene.lighting.light.cast_shadows = false;
    scene.lighting.environment = Environment {
        intensity: 0.04,
        background: Background::Color(Vec3::new(0.004, 0.006, 0.015)),
        ..Default::default()
    };
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 7.0, 11.0),
        target: Vec3::new(0.0, 0.5, 0.0),
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

/// A point light's shadow in two paraboloid hemispheres instead of six
/// cube faces (`PointShadows::Paraboloid`): `point-spot-lights@paraboloid`
/// (its one path, held to a frame) and `shadows-local-8@paraboloid` (its
/// cost at eight shadowed lights).
pub(super) fn paraboloid(g: &mut GfxScene) -> Result<(), String> {
    g.desc.point_shadows = PointShadows::Paraboloid;
    Ok(())
}

/// `shadows-local-8`: the shrine court at night lit by ten shadowed
/// lights where the default quality keeps eight shadows: six stone
/// lanterns in a ring round the torii, the bench and the stone ball (each
/// a point light in its fire box), two spots hung under the gate's tie
/// beam aimed down at the flags before it, and two lanterns far back by
/// the wall whose shadows fall past the budget and are left out (the
/// farthest and faintest at the camera). The gate's posts, the bench and
/// the ball throw a star of shadows, one from each light near it.
pub(super) fn shadows_local_8(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let rubble = court(&mut scene);
    night(&mut scene);
    kit::prop(&mut scene, "torii").place(&mut scene, Vec3::new(0.0, 0.0, -2.0), 0.0, 4.2);
    kit::prop(&mut scene, "stone_bench").place(&mut scene, Vec3::new(-2.6, 0.0, 0.6), 0.3, 0.48);
    let plinth = scene.add_mesh(kit::block(
        Vec3::new(1.9, 0.0, -0.9),
        Vec3::new(2.9, 0.4, 0.1),
        1.0,
    ));
    scene.add_instance(plinth, rubble, Mat4::IDENTITY);
    let stone = scene.add_material(Material {
        base_color: [0.42, 0.4, 0.37, 1.0],
        roughness: 0.75,
        ..Default::default()
    });
    let ball = scene.add_mesh(shapes::sphere(48, 32));
    scene.add_instance(
        ball,
        stone,
        Mat4::from_scale_rotation_translation(
            Vec3::splat(0.8),
            glam::Quat::IDENTITY,
            Vec3::new(2.4, 0.8, -0.4),
        ),
    );
    let lantern = kit::prop(&mut scene, "toro");
    let ring = (0..6)
        .map(|k| {
            let a = std::f32::consts::TAU * (k as f32 + 0.5) / 6.0;
            Vec3::new(6.6 * a.sin(), 0.0, -0.6 + 5.4 * a.cos())
        })
        .chain([Vec3::new(-11.0, 0.0, -7.6), Vec3::new(11.5, 0.0, -7.8)]);
    let first = scene.objects.instances.len();
    let fires: Vec<Vec3> = ring
        .map(|foot| toro(&mut scene, &lantern, foot, (-foot.x).atan2(-foot.z), 1.7))
        .collect();
    // Each light hangs inside its own lantern's fire box, whose roof and
    // base would shade it into a ring of black wedges: the lanterns cast
    // nothing, and the gate, the bench and the ball throw the shadows.
    for i in &mut scene.objects.instances[first..] {
        i.cast_shadows = false;
    }
    for (i, fire) in fires.iter().enumerate() {
        light_toro(&mut scene, *fire, if i < 6 { 26.0 } else { 16.0 }, true);
    }
    // A wide ring and short reaches, so each lantern's pool stands apart
    // and every caster's shadow runs out of it as one long dark spoke
    // instead of every light filling the others' shadows.
    for l in &mut scene.lighting.lights {
        l.range = 8.0;
    }
    // The two spots under the tie beam (inserted among the lanterns: the
    // nearest and brightest lights keep their shadows).
    for (k, x) in [-1.1f32, 1.1].into_iter().enumerate() {
        scene.lighting.lights.insert(
            3 + k,
            LightDesc {
                kind: LightKind::Spot {
                    direction: Vec3::new(0.0, -1.0, 0.45).normalize(),
                    angle_degrees: 46.0,
                    penumbra: 0.4,
                },
                position: Vec3::new(x, 3.2, -1.85),
                color: Vec3::new(1.0, 0.85, 0.66),
                intensity: 60.0,
                range: 9.0,
                radius: 0.0,
                cast_shadows: true,
                mobility: og_render::LightMobility::Movable,
            },
        );
    }
    scene.frame.camera = Camera {
        position: Vec3::new(0.4, 4.2, 10.0),
        target: Vec3::new(0.0, 0.3, -1.2),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
