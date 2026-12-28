//! What puffs (smoke, dust) take from the sun, against what the law of
//! Beer and Lambert gives for as many of them.

use glam::{Mat4, Vec3};
use og_render::{
    Background, Burst, Camera, ColorSpace, EmitterShape, Exposure, FxLook, Material, Mips,
    ParticleEmitter, ParticleSystem, Projection, RenderDesc, RenderScene, RenderTarget, Renderer,
    TextureData, Tonemap, shapes,
};

const COVER: f32 = 0.1;
const SIZE: f32 = 0.4;
const COUNT: u32 = 8000;
const HALF: Vec3 = Vec3::new(6.0, 1.5, 6.0);

/// The mean linear light of the ground's middle, which only the sun lights,
/// under a box of puffs centred `height` over it that scatter by `phase`.
fn ground(renderer: &mut Renderer, puffs: Option<(f32, f32)>) -> f32 {
    let mut scene = RenderScene::new();
    // From under the eye's near fade: no puff shows, only what they shade.
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 0.25, 0.0),
        target: Vec3::ZERO,
        up: Vec3::Z,
        projection: Projection::Orthographic { height: 6.0 },
        near: 0.05,
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    scene.lighting.environment.intensity = 0.0;
    scene.lighting.light.direction_to_light = Vec3::new(0.25, 1.0, 0.1).normalize();
    scene.lighting.light.color = Vec3::ONE;
    scene.lighting.light.intensity = 2.5;
    scene.lighting.light.cast_shadows = true;
    scene.look.post.tonemap = Tonemap::None;
    scene.look.post.bloom = None;
    scene.look.post.gi = None;
    scene.look.post.ssr = None;
    scene.look.post.ao = None;
    let floor = scene.add_mesh(shapes::cuboid(Vec3::new(40.0, 1.0, 40.0)));
    let white = scene.add_material(Material {
        base_color: [0.8, 0.8, 0.8, 1.0],
        roughness: 1.0,
        ..Default::default()
    });
    scene.add_instance(floor, white, Mat4::from_translation(-0.5 * Vec3::Y));
    if let Some((height, phase)) = puffs {
        let square = scene.add_texture(TextureData {
            width: 1,
            height: 1,
            rgba: vec![255; 4],
            color_space: ColorSpace::Linear,
            mips: Mips::None,
        });
        let emitter = scene.add_emitter(ParticleEmitter {
            max_particles: COUNT,
            shape: EmitterShape::Box { half_extents: HALF },
            rate: 0.0,
            bursts: vec![Burst {
                time: 0.0,
                count: COUNT,
                cycles: 1,
                interval: 0.0,
            }],
            lifetime: [100.0; 2],
            speed: [0.0; 2],
            size: [SIZE; 2],
            color: [1.0, 1.0, 1.0, COVER],
            gravity: Vec3::ZERO,
            texture: Some(square),
            look: Some(FxLook::Medium {
                phase,
                thick: 0.0,
                torn: 0.0,
            }),
            ..Default::default()
        });
        scene.effects.particles.push(ParticleSystem::new(
            1,
            emitter,
            Mat4::from_translation(height * Vec3::Y),
            7,
            0,
        ));
    }
    for tick in 1..4 {
        scene.frame.tick = tick;
        for s in &mut scene.effects.particles {
            s.tick = tick;
        }
        renderer
            .render_capture(&scene, &RenderTarget::Offscreen)
            .expect("render");
    }
    let image = renderer.read_offscreen().expect("capture");
    let linear = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let pixels = image.pixels.as_chunks::<4>().0;
    pixels.iter().map(|p| linear(p[1])).sum::<f32>() / pixels.len() as f32
}

#[test]
#[ignore = "requires GPU"]
fn an_even_cloud_of_puffs_lets_through_what_beer_and_lambert_give() {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: 256,
        height: 256,
        ..Default::default()
    })
    .expect("renderer");
    let clear = ground(&mut renderer, None);
    assert!((0.2..0.95).contains(&clear), "the bare ground: {clear}");
    // How many puffs a ray to the sun crosses: they face it, so each takes
    // its square, whatever the ray's slant, of the box's section across it.
    let sun = Vec3::new(0.25, 1.0, 0.1).normalize();
    let crossed = COUNT as f32 * SIZE * SIZE / (4.0 * HALF.x * HALF.z * sun.y);
    // (Over the ground whole; half of it sunk in the ground.)
    for (height, share) in [(1.8, 1.0), (0.0, 0.5)] {
        for phase in [0.0_f32, 0.6] {
            let got = ground(&mut renderer, Some((height, phase))) / clear;
            // Puffs strewn at random: a ray crosses a Poisson number of them.
            let one = (1.0 - COVER).powf(1.0 - phase * phase);
            let want = (-share * crossed * (1.0 - one)).exp();
            println!("height {height} phase {phase}: {got:.3} of the sun, {want:.3} by the law");
            assert!((got - want).abs() < 0.04, "{got} against {want}");
        }
    }
}
