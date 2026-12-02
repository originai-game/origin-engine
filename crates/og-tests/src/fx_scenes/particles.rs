//! Campfire particles, trails, ribbons and beams.

use super::*;

/// A campfire's emitters: flames (a sprite sheet), smoke (alpha, soft) and
/// embers (velocity-stretched, bouncing off the depth buffer).
pub struct Campfire {
    pub flames: EmitterHandle,
    pub smoke: EmitterHandle,
    pub embers: EmitterHandle,
}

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
            mode: SheetMode::OverLife { cycles: 1.0 },
            blend: false,
        },
        blend: Some(ParticleBlend::Additive),
        soft_distance: 0.3,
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
        color_over_life: ColorCurve::new(&[
            (0.0, [0.06, 0.05, 0.05, 0.0]),
            (0.15, [0.07, 0.06, 0.06, 0.55]),
            (1.0, [0.12, 0.12, 0.13, 0.0]),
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
        blend: Some(ParticleBlend::Alpha),
        soft_distance: 0.6,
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
        blend: Some(ParticleBlend::Additive),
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

pub(crate) fn logs(scene: &mut RenderScene, at: Vec3) {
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

/// A moonlit night under the plain sky (no look), a faint ambient: the
/// campfires carry the shot.
pub(crate) fn camp_night(scene: &mut RenderScene) {
    let moon = Vec3::new(-0.3, 0.6, -0.6);
    scene.lighting.light = DirectionalLight {
        direction_to_light: moon,
        color: Vec3::new(0.5, 0.6, 1.0),
        intensity: 0.25,
        ..Default::default()
    };
    scene.lighting.environment = Environment {
        sky: ProceduralSky {
            sun_direction: moon,
            sun_color: Vec3::new(0.3, 0.35, 0.5),
            look: None,
        },
        intensity: 0.06,
        background: Background::Color(Vec3::new(0.008, 0.01, 0.022)),
        ..Environment::default()
    };
}

/// Night camp: a campfire (flames, smoke, embers bouncing on the ground), a
/// magic fountain (local space, noise), sparkles on a sphere's surface (a
/// mesh emitter) and a spark burst; bloom and exposure.
pub fn particles_scene() -> RenderScene {
    let mut scene = RenderScene::new();
    terrain(&mut scene, 40.0);
    camp_night(&mut scene);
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
        space: SimulationSpace::Local,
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
        ..Default::default()
    });
    scene.effects.particles.push(ParticleSystem::new(
        40,
        burst,
        Mat4::from_translation(Vec3::new(0.9, 0.6, 1.6)) * Mat4::from_rotation_z(-0.6),
        5,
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

/// Ticks the scene's clocks to the frame (60 ticks per second).
pub fn tick_update(scene: &mut RenderScene, frame: u32) {
    tick_all(scene, frame as u64);
}
