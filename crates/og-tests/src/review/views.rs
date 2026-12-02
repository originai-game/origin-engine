//! Views: render targets, secondary cameras, mirrors, depth targets, split screen.
//!
//! Both scenes stand in one room: a floor, a back and a left wall, a red
//! box, a green pillar, a blue sphere (the figure) and a yellow box under
//! an afternoon sun.

use crate::registry::{GfxScene, SceneDef};
use glam::{Mat4, Quat, Vec2, Vec3};
use og_render::{
    Camera, MirrorQuad, RenderScene, RenderTargetDesc, StandardMaterial, View, ViewTarget, shapes,
};

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("views", views),
    SceneDef::new("views-split", views_split),
];

fn colour(r: f32, g: f32, b: f32) -> StandardMaterial {
    StandardMaterial {
        color: Vec3::new(r, g, b),
        roughness: 0.6,
        ..Default::default()
    }
}

/// The room, seen from its front.
fn room() -> RenderScene {
    let mut scene = RenderScene::new();
    crate::stage::light::physical_light_under(&mut scene, Vec3::new(-0.4, 0.8, 0.5));
    let mut put = |mesh, m: StandardMaterial, t: Mat4| {
        let mesh = scene.add_mesh(mesh);
        let h = scene.add_standard_material(m);
        scene.add_instance(mesh, h, t);
    };
    put(
        shapes::plane(12.0, 6.0),
        colour(0.55, 0.52, 0.48),
        Mat4::IDENTITY,
    );
    // Back and left walls.
    put(
        shapes::cuboid(Vec3::new(12.0, 3.0, 0.2)),
        colour(0.7, 0.68, 0.62),
        Mat4::from_translation(Vec3::new(0.0, 1.5, -6.0)),
    );
    put(
        shapes::cuboid(Vec3::new(0.2, 3.0, 12.0)),
        colour(0.45, 0.55, 0.65),
        Mat4::from_translation(Vec3::new(-6.0, 1.5, 0.0)),
    );
    put(
        shapes::cuboid(Vec3::splat(1.0)),
        colour(0.85, 0.15, 0.1),
        Mat4::from_rotation_translation(Quat::from_rotation_y(0.4), Vec3::new(-2.0, 0.5, -2.0)),
    );
    put(
        shapes::cuboid(Vec3::new(0.6, 2.4, 0.6)),
        colour(0.15, 0.7, 0.2),
        Mat4::from_translation(Vec3::new(2.5, 1.2, -3.0)),
    );
    put(
        shapes::sphere(32, 16),
        colour(0.15, 0.3, 0.9),
        Mat4::from_scale_rotation_translation(
            Vec3::splat(0.9),
            Quat::IDENTITY,
            Vec3::new(0.3, 0.9, 0.5),
        ),
    );
    put(
        shapes::cuboid(Vec3::new(0.8, 0.8, 0.8)),
        colour(0.95, 0.8, 0.1),
        Mat4::from_translation(Vec3::new(3.0, 0.4, 1.5)),
    );
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 2.6, 7.5),
        target: Vec3::new(0.0, 1.0, 0.0),
        ..Default::default()
    };
    scene
}

/// A flat unlit screen showing `texture` (a render target's colour or
/// depth).
fn screen(scene: &mut RenderScene, texture: og_render::TextureHandle, w: f32, h: f32, at: Mat4) {
    let mesh = scene.add_mesh(shapes::plane_xy(w, h));
    let m = scene.add_standard_material(StandardMaterial {
        map: texture.slot(),
        unlit: 1,
        ..Default::default()
    });
    scene.add_instance(mesh, m, at);
}

/// Puts `i`, the last instance, on layer 1 alone (mask 2).
fn on_layer_one(scene: &mut RenderScene, i: usize) {
    scene.objects.instance_layers.resize(i + 1, 1);
    scene.objects.instance_layers[i] = 2;
}

/// What a secondary camera draws, on layers the main camera leaves out:
/// an opaque magenta cube, a translucent cyan glass box (out of the
/// shadow maps: the main frame keeps no trace of it), a pink world
/// sprite, a green particle fountain and a yellow line loop, each on
/// layer 1 alone (mask 2), in front of the monitor's corner camera.
fn layer_one(scene: &mut RenderScene) {
    let ghost = scene.add_mesh(shapes::cuboid(Vec3::splat(0.7)));
    let magenta = scene.add_standard_material(colour(0.9, 0.1, 0.8));
    scene.add_instance(
        ghost,
        magenta,
        Mat4::from_translation(Vec3::new(-1.0, 0.35, 2.0)),
    );
    on_layer_one(scene, scene.objects.instances.len() - 1);
    let glass = scene.add_mesh(shapes::cuboid(Vec3::splat(1.1)));
    let m = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.1, 0.9, 0.95),
        emissive: Vec3::new(0.05, 0.35, 0.4),
        opacity: 0.6,
        transparent: 1,
        ..Default::default()
    });
    scene.add_instance(glass, m, Mat4::from_translation(Vec3::new(-2.6, 0.7, 2.4)));
    let i = scene.objects.instances.len() - 1;
    scene.objects.instances[i].cast_shadows = false;
    on_layer_one(scene, i);
    scene.add_sprite(og_render::Sprite {
        position: Vec3::new(1.4, 1.3, 2.6),
        size: Vec2::new(1.2, 1.2),
        color: [1.0, 0.2, 0.65, 1.0],
        ..Default::default()
    });
    let i = scene.sprite.sprites.len() - 1;
    scene.sprite.sprite_layers.resize(i + 1, 1);
    scene.sprite.sprite_layers[i] = 2;
    let e = scene.add_emitter(og_render::ParticleEmitter {
        rate: 90.0,
        lifetime: [1.4, 1.6],
        speed: [0.5, 0.7],
        size: [0.45, 0.6],
        gravity: Vec3::ZERO,
        color: [0.1, 0.85, 0.15, 1.0],
        blend: Some(og_render::ParticleBlend::Alpha),
        ..Default::default()
    });
    scene.effects.particles.push(og_render::ParticleSystem::new(
        7,
        e,
        Mat4::from_translation(Vec3::new(2.0, 0.2, 2.4)),
        0x51e8,
        0,
    ));
    scene.effects.particle_layers = vec![2; scene.effects.particles.len()];
    let c = Vec3::new(3.6, 1.2, 3.4);
    scene.effects.lines.push(og_render::Lines {
        points: vec![
            c + Vec3::new(-0.8, -0.8, 0.0),
            c + Vec3::new(0.8, -0.8, 0.0),
            c + Vec3::new(0.8, 0.8, 0.0),
            c + Vec3::new(-0.8, 0.8, 0.0),
        ],
        color: [1.0, 0.95, 0.1, 1.0],
        mode: og_render::LineMode::Loop,
        width: 0.12,
        world_width: true,
        ..Default::default()
    });
    let i = scene.effects.lines.len() - 1;
    scene.effects.line_layers.resize(i + 1, 1);
    scene.effects.line_layers[i] = 2;
}

/// Render targets and secondary cameras, in the room seen from its front
/// right:
/// - the monitor in the middle of the back wall: a security camera in the
///   corner (`ViewTarget::Texture`, 480×270) drawing layers 0 and 1, so it
///   shows what the main camera (layer 0) leaves out: a magenta cube, a
///   glass box, a world sprite, a particle fountain and a line loop
///   (`instance_layers`, `sprite_layers`, `particle_layers`,
///   `line_layers`);
/// - the mirror on the left wall (`View::mirror`, a mirrored camera with
///   an oblique near plane, into an HDR `Rgba16Float` target shown as
///   emitted light, exposed with the frame): the figure and the room
///   behind the camera;
/// - the screen on the back wall's left: a view's depth texture
///   (`RenderTargetDesc::depth`, the view's depth prepass, near 0.1 and
///   far 20) read by an unlit material, nearer darker; the magenta cube,
///   off the view's layers, writes none.
fn views(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = room();
    layer_one(&mut scene);
    let monitor = scene.add_render_target(RenderTargetDesc {
        width: 480,
        height: 270,
        ..Default::default()
    });
    screen(
        &mut scene,
        monitor.color,
        3.2,
        1.8,
        Mat4::from_translation(Vec3::new(0.0, 1.9, -5.85)),
    );
    scene.frame.views.push(View {
        camera: Camera {
            position: Vec3::new(5.5, 2.8, 5.5),
            target: Vec3::new(-1.0, 0.6, -1.0),
            ..Default::default()
        },
        target: ViewTarget::Texture(monitor),
        layers: 3,
        ..Default::default()
    });
    let depth = scene.add_render_target(RenderTargetDesc {
        width: 320,
        height: 180,
        depth: true,
        ..Default::default()
    });
    scene.frame.views.push(View {
        camera: Camera {
            position: Vec3::new(-1.0, 1.6, 5.0),
            target: Vec3::new(0.5, 1.0, -3.0),
            near: 0.1,
            far: 20.0,
            ..Default::default()
        },
        target: ViewTarget::Texture(depth),
        ..Default::default()
    });
    screen(
        &mut scene,
        depth.depth.expect("asked for"),
        2.4,
        1.35,
        Mat4::from_translation(Vec3::new(-3.9, 1.9, -5.85)),
    );
    scene.frame.camera = Camera {
        position: Vec3::new(4.2, 2.5, 7.0),
        target: Vec3::new(-1.8, 1.2, -2.0),
        ..Default::default()
    };
    let mirror = scene.add_render_target(RenderTargetDesc {
        width: 512,
        height: 384,
        format: og_render::TargetFormat::Rgba16Float,
        ..Default::default()
    });
    // On the left wall, facing +x.
    let at = Mat4::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        Vec3::new(-5.85, 1.4, 0.0),
    );
    let (w, h) = (4.0, 2.4);
    let glass = scene.add_mesh(shapes::plane_xy(w, h));
    let m = scene.add_standard_material(StandardMaterial {
        color: Vec3::ZERO,
        emissive: Vec3::ONE,
        emissiveMap: mirror.color.slot(),
        ..Default::default()
    });
    scene.add_instance(glass, m, at);
    scene.frame.views.push(View {
        camera: scene.frame.camera,
        target: ViewTarget::Texture(mirror),
        mirror: Some(MirrorQuad {
            transform: at,
            width: w,
            height: h,
        }),
        ..Default::default()
    });
    // The fountain's age.
    crate::stage::clock::tick_all(&mut scene, 60);
    g.scene = scene;
    Ok(())
}

/// Split screen (`ViewTarget::Viewport`, `View::order`): the room drawn
/// twice over the main frame, the left half from the front, the right
/// half from above.
fn views_split(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = room();
    scene.frame.views.push(View {
        camera: Camera {
            position: Vec3::new(-1.0, 2.0, 6.0),
            target: Vec3::new(-0.5, 0.8, 0.0),
            ..Default::default()
        },
        target: ViewTarget::Viewport([0.0, 0.0, 0.5, 1.0]),
        ..Default::default()
    });
    scene.frame.views.push(View {
        camera: Camera {
            position: Vec3::new(0.5, 11.0, 2.5),
            target: Vec3::new(0.5, 0.0, -0.5),
            ..Default::default()
        },
        target: ViewTarget::Viewport([0.5, 0.0, 0.5, 1.0]),
        order: 1,
        ..Default::default()
    });
    g.scene = scene;
    Ok(())
}
