//! A campfire: its flames, smoke and embers ([`campfire`], placed by
//! [`light_campfire`]) and its logs in a ring of stones ([`logs`]).

use crate::stage::textures::{flame_sheet, smoke_texture, spark_texture};
use glam::{Mat4, Vec3};
use og_render::{
    Burst, ColorCurve, Curve, EmitterHandle, EmitterShape, FxLook, Material, ParticleAlign,
    ParticleCollision, ParticleEmitter, ParticleNoise, ParticleSystem, RenderScene, SheetMode,
    SpriteSheet, shapes,
};

/// A campfire's emitters: flames (a sprite sheet, a glow with a core),
/// smoke (a lit medium, the default look) and embers (velocity-stretched,
/// bouncing off the depth buffer).
pub struct Campfire {
    pub flames: EmitterHandle,
    pub smoke: EmitterHandle,
    pub embers: EmitterHandle,
}

/// A campfire's emitters added to `scene` (their textures generated).
pub fn campfire(scene: &mut RenderScene) -> Campfire {
    let flame = flame_sheet(scene);
    let smoke_tex = smoke_texture(scene);
    let spark = spark_texture(scene);
    let flames = scene.add_emitter(ParticleEmitter {
        max_particles: 160,
        shape: EmitterShape::Cone {
            angle_degrees: 12.0,
            radius: 0.28,
        },
        rate: 70.0,
        lifetime: [0.55, 0.9],
        speed: [0.6, 1.1],
        size: [0.55, 0.85],
        size_over_life: Curve::new(&[(0.0, 0.6), (0.3, 1.0), (1.0, 0.35)]),
        color_over_life: ColorCurve::new(&[
            (0.0, [1.0, 1.0, 1.0, 0.0]),
            (0.12, [1.0, 1.0, 1.0, 1.0]),
            (0.7, [1.0, 0.8, 0.6, 0.8]),
            (1.0, [0.6, 0.3, 0.2, 0.0]),
        ]),
        color: [1.5, 1.05, 0.8, 1.0],
        rotation_degrees: [-12.0, 12.0],
        gravity: Vec3::new(0.0, 1.2, 0.0),
        drag: 0.8,
        noise: ParticleNoise {
            strength: 1.2,
            frequency: 1.5,
            scroll: 0.8,
        },
        texture: Some(flame),
        sheet: SpriteSheet {
            columns: 4,
            rows: 4,
            frames: 16,
            directions: 1,
            mode: SheetMode::OverLife { cycles: 1.0 },
            blend: false,
        },
        // A flame's dense core hides the flames behind it.
        look: Some(FxLook::Emissive {
            opacity: 0.35,
            exposure_weight: 1.0,
        }),
        ..Default::default()
    });
    let smoke = scene.add_emitter(ParticleEmitter {
        max_particles: 120,
        shape: EmitterShape::Cone {
            angle_degrees: 10.0,
            radius: 0.2,
        },
        rate: 22.0,
        lifetime: [2.6, 3.6],
        speed: [0.6, 0.9],
        size: [0.5, 0.8],
        size_over_life: Curve::new(&[(0.0, 0.5), (1.0, 2.6)]),
        // Wood smoke's albedo: a sooty grey, paler as it thins.
        color_over_life: ColorCurve::new(&[
            (0.0, [0.22, 0.2, 0.19, 0.0]),
            (0.15, [0.26, 0.24, 0.23, 0.55]),
            (1.0, [0.42, 0.42, 0.44, 0.0]),
        ]),
        color: [1.0; 4],
        rotation_degrees: [0.0, 360.0],
        angular_velocity_degrees: [-30.0, 30.0],
        gravity: Vec3::new(0.25, 0.35, 0.0),
        drag: 0.4,
        noise: ParticleNoise {
            strength: 0.6,
            frequency: 0.6,
            scroll: 0.3,
        },
        texture: Some(smoke_tex),
        ..Default::default()
    });
    let embers = scene.add_emitter(ParticleEmitter {
        max_particles: 200,
        shape: EmitterShape::Sphere {
            radius: 0.25,
            surface: false,
        },
        spread_degrees: 35.0,
        rate: 40.0,
        bursts: vec![Burst {
            time: 0.0,
            count: 30,
            cycles: 1,
            interval: 0.0,
        }],
        lifetime: [1.2, 2.2],
        speed: [1.8, 3.4],
        size: [0.035, 0.06],
        size_over_life: Curve::linear(1.0, 0.4),
        color_over_life: ColorCurve::new(&[
            (0.0, [1.0, 0.9, 0.6, 1.0]),
            (0.6, [1.0, 0.5, 0.2, 1.0]),
            (1.0, [0.8, 0.2, 0.1, 0.0]),
        ]),
        color: [8.0, 4.0, 1.5, 1.0],
        gravity: Vec3::new(0.0, -4.0, 0.0),
        drag: 0.3,
        noise: ParticleNoise {
            strength: 2.0,
            frequency: 1.2,
            scroll: 1.0,
        },
        texture: Some(spark),
        look: Some(FxLook::EMISSIVE),
        align: ParticleAlign::Velocity { stretch: 0.04 },
        collision: Some(ParticleCollision {
            bounce: 0.35,
            friction: 0.3,
            ..Default::default()
        }),
        ..Default::default()
    });
    Campfire {
        flames,
        smoke,
        embers,
    }
}

/// Places a campfire's systems at `at` (ids from `id`).
pub fn light_campfire(scene: &mut RenderScene, fire: &Campfire, at: Vec3, id: u64) {
    let t = Mat4::from_translation(at);
    for (k, e) in [fire.smoke, fire.flames, fire.embers]
        .into_iter()
        .enumerate()
    {
        let lift = if k == 0 { 0.4 } else { 0.05 };
        scene.effects.particles.push(ParticleSystem::new(
            id + k as u64,
            e,
            Mat4::from_translation(Vec3::Y * lift) * t,
            0x5eed + id + k as u64,
            0,
        ));
    }
}

/// A campfire's logs and its ring of stones at `at`.
pub fn logs(scene: &mut RenderScene, at: Vec3) {
    let log = scene.add_mesh(shapes::cuboid(Vec3::new(0.9, 0.12, 0.12)));
    let wood = scene.add_material(Material {
        base_color: [0.16, 0.09, 0.05, 1.0],
        roughness: 0.9,
        emissive: [0.25, 0.06, 0.0],
        ..Default::default()
    });
    for i in 0..4 {
        let a = i as f32 * std::f32::consts::FRAC_PI_2 + 0.4;
        scene.add_instance(
            log,
            wood,
            Mat4::from_translation(at + Vec3::new(0.0, 0.08, 0.0))
                * Mat4::from_rotation_y(a)
                * Mat4::from_rotation_z(0.25),
        );
    }
    let stone = scene.add_mesh(shapes::sphere(10, 8));
    let rock = scene.add_material(Material {
        base_color: [0.35, 0.33, 0.31, 1.0],
        roughness: 0.85,
        ..Default::default()
    });
    for i in 0..9 {
        let a = i as f32 / 9.0 * std::f32::consts::TAU;
        scene.add_instance(
            stone,
            rock,
            Mat4::from_translation(at + Vec3::new(a.cos() * 0.62, 0.05, a.sin() * 0.62))
                * Mat4::from_scale(Vec3::new(0.26, 0.17, 0.22)),
        );
    }
}
