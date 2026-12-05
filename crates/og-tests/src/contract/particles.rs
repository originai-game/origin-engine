//! The particle determinism fixture (`tests/effects.rs`): a night camp
//! whose systems cover both simulation paths' features.

use crate::stage::campfire::{campfire, light_campfire, logs};
use crate::stage::ground::terrain;
use crate::stage::light::night;
use crate::stage::textures::spark_texture;
use glam::{Mat4, Vec3};
use og_render::{
    Bloom, Burst, Camera, ColorCurve, Curve, EmitterShape, FxLook, LightDesc, Material,
    ParticleAlign, ParticleCollision, ParticleEmitter, ParticleNoise, ParticleSystem, RenderScene,
    SceneCollider, SimulationSpace, shapes,
};

/// Night camp: a campfire (flames, smoke, embers bouncing on the ground), a
/// magic fountain (local space, noise, falling back onto its stone),
/// sparkles on a sphere's surface (a
/// mesh emitter), a spark burst and a brazier's embers, colliding with the
/// ground, the rune stone and the brazier; bloom and exposure.
pub fn particles_scene() -> RenderScene {
    let mut scene = RenderScene::new();
    terrain(&mut scene, 40.0);
    night(&mut scene);
    let fire = campfire(&mut scene);
    logs(&mut scene, Vec3::ZERO);
    light_campfire(&mut scene, &fire, Vec3::ZERO, 10);
    // A rune stone with a fountain of blue magic above it.
    let pillar = scene.add_mesh(shapes::cuboid(Vec3::new(0.5, 1.4, 0.5)));
    let stone = scene.add_material(Material {
        base_color: [0.4, 0.4, 0.45, 1.0],
        roughness: 0.7,
        ..Default::default()
    });
    scene.add_instance(
        pillar,
        stone,
        Mat4::from_translation(Vec3::new(-2.6, 0.7, -1.4)),
    );
    let spark = spark_texture(&mut scene);
    let magic = scene.add_emitter(ParticleEmitter {
        max_particles: 300,
        shape: EmitterShape::Cone {
            angle_degrees: 18.0,
            radius: 0.1,
        },
        rate: 120.0,
        lifetime: [1.0, 1.6],
        speed: [2.6, 3.2],
        size: [0.05, 0.09],
        color_over_life: ColorCurve::new(&[
            (0.0, [0.6, 0.9, 1.0, 1.0]),
            (0.7, [0.4, 0.5, 1.0, 1.0]),
            (1.0, [0.6, 0.2, 1.0, 0.0]),
        ]),
        color: [2.0, 3.5, 6.0, 1.0],
        gravity: Vec3::new(0.0, -4.5, 0.0),
        noise: ParticleNoise {
            strength: 1.5,
            frequency: 2.0,
            scroll: 0.5,
        },
        texture: Some(spark),
        collision: Some(ParticleCollision::default()),
        space: SimulationSpace::Local,
        look: Some(FxLook::EMISSIVE),
        ..Default::default()
    });
    scene.effects.particles.push(ParticleSystem::new(
        20,
        magic,
        Mat4::from_translation(Vec3::new(-2.6, 1.4, -1.4)),
        77,
        0,
    ));
    // Sparkles over an orb's surface.
    let orb_mesh = shapes::sphere(24, 16);
    let orb = scene.add_mesh(orb_mesh);
    let glass = scene.add_material(Material {
        base_color: [0.1, 0.05, 0.15, 1.0],
        metallic: 0.2,
        roughness: 0.15,
        emissive: [0.4, 0.1, 0.6],
        ..Default::default()
    });
    let orb_at =
        Mat4::from_translation(Vec3::new(2.4, 0.9, -1.0)) * Mat4::from_scale(Vec3::splat(1.2));
    scene.add_instance(orb, glass, orb_at);
    let sparkle = scene.add_emitter(ParticleEmitter {
        max_particles: 160,
        shape: EmitterShape::Mesh { mesh: orb },
        rate: 90.0,
        lifetime: [0.6, 1.2],
        speed: [0.15, 0.4],
        size: [0.03, 0.06],
        size_over_life: Curve::new(&[(0.0, 0.0), (0.2, 1.0), (1.0, 0.0)]),
        color: [6.0, 2.5, 8.0, 1.0],
        gravity: Vec3::ZERO,
        texture: Some(spark),
        look: Some(FxLook::EMISSIVE),
        ..Default::default()
    });
    scene
        .effects
        .particles
        .push(ParticleSystem::new(30, sparkle, orb_at, 99, 0));
    // A spark burst every second against the pillar's base.
    let burst = scene.add_emitter(ParticleEmitter {
        max_particles: 120,
        shape: EmitterShape::Point,
        spread_degrees: 70.0,
        rate: 0.0,
        bursts: vec![Burst {
            time: 0.0,
            count: 60,
            cycles: 1,
            interval: 0.0,
        }],
        duration: 1.0,
        lifetime: [0.5, 0.9],
        speed: [3.0, 5.0],
        size: [0.03, 0.05],
        color_over_life: ColorCurve::new(&[
            (0.0, [1.0, 0.95, 0.7, 1.0]),
            (1.0, [1.0, 0.4, 0.1, 0.0]),
        ]),
        color: [10.0, 7.0, 3.0, 1.0],
        gravity: Vec3::new(0.0, -9.0, 0.0),
        texture: Some(spark),
        align: ParticleAlign::Velocity { stretch: 0.05 },
        collision: Some(ParticleCollision::default()),
        look: Some(FxLook::EMISSIVE),
        ..Default::default()
    });
    scene.effects.particles.push(ParticleSystem::new(
        40,
        burst,
        Mat4::from_translation(Vec3::new(0.9, 0.6, 1.6)) * Mat4::from_rotation_z(-0.6),
        5,
        0,
    ));
    // What the colliding particles meet: the ground, the rune stone and a
    // brazier sunk into the ground, whose embers are born inside it and
    // fall back onto the ground within it.
    let brazier_at = Vec3::new(1.4, 0.15, 0.6);
    scene.world.colliders = vec![
        SceneCollider::Plane {
            normal: Vec3::Y,
            offset: 0.0,
        },
        SceneCollider::Box {
            transform: Mat4::from_translation(Vec3::new(-2.6, 0.7, -1.4)),
            half_extents: Vec3::new(0.25, 0.7, 0.25),
        },
        SceneCollider::Box {
            transform: Mat4::from_translation(brazier_at),
            half_extents: Vec3::splat(0.3),
        },
    ];
    let embers = scene.add_emitter(ParticleEmitter {
        max_particles: 200,
        shape: EmitterShape::Point,
        spread_degrees: 35.0,
        rate: 80.0,
        lifetime: [1.0, 1.4],
        speed: [2.0, 3.5],
        size: [0.03, 0.05],
        color: [8.0, 3.0, 0.8, 1.0],
        gravity: Vec3::new(0.0, -9.0, 0.0),
        texture: Some(spark),
        collision: Some(ParticleCollision::default()),
        look: Some(FxLook::EMISSIVE),
        ..Default::default()
    });
    scene.effects.particles.push(ParticleSystem::new(
        50,
        embers,
        Mat4::from_translation(brazier_at + Vec3::Y * 0.05),
        11,
        0,
    ));
    scene.lighting.lights = vec![
        LightDesc {
            position: Vec3::new(0.0, 0.7, 0.0),
            color: Vec3::new(1.0, 0.55, 0.25),
            intensity: 9.0,
            range: 10.0,
            cast_shadows: true,
            ..Default::default()
        },
        LightDesc {
            position: Vec3::new(-2.6, 2.2, -1.4),
            color: Vec3::new(0.3, 0.5, 1.0),
            intensity: 3.0,
            range: 6.0,
            ..Default::default()
        },
    ];
    scene.look.post.bloom = Some(Bloom {
        threshold: 1.0,
        knee: 0.6,
        intensity: 0.7,
    });
    scene.frame.camera = Camera {
        position: Vec3::new(0.4, 2.6, 6.5),
        target: Vec3::new(0.0, 0.9, -0.5),
        ..Default::default()
    };
    scene
}
