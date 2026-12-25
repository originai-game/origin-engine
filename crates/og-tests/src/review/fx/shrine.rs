//! `fx-shrine`: effect materials and the plain trail, ribbon and beam
//! paths about the shrine gate. Every texture is generated here.

use crate::registry::GfxScene;
use crate::stage::clock::tick_all;
use crate::stage::kit;
use crate::stage::textures::texture;
use crate::stage::textures::{beam_texture, smooth, tiling_fbm};
use glam::{Mat4, Vec2, Vec3};
use og_render::geometry::primitives::{ring, torus};
use og_render::{
    Beam, Camera, ColorCurve, ColorSpace, Curve, EffectChannel, EffectMaterial, EffectMesh,
    EffectTexture, EffectUv, EffectValue, EmitterShape, Erosion, Flow, Fresnel, FxLook, LightDesc,
    Material, MaterialShader, Mips, ParamKind, ParticleEmitter, ParticleSystem, RenderScene,
    Ribbon, RibbonPoint, RibbonUv, ShaderParam, TextureHandle, Trail, TrailStyle, shapes,
};

/// Tiling greyscale noise (erosion, flow, smoke shapes), linear.
pub(super) fn noise_texture(scene: &mut RenderScene, period: i32, seed: u32) -> TextureHandle {
    let mut t = texture(128, ColorSpace::Linear, |u, v| {
        let n = tiling_fbm(u, v, period, seed);
        let g = ((n - 0.15) / 0.7).clamp(0.0, 1.0);
        let b = (g * 255.0) as u8;
        [b, b, b, 255]
    });
    t.mips = Mips::Generate;
    scene.add_texture(t)
}

/// A flow map: a swirl about the centre in red and green (0.5 still).
fn swirl_flow(scene: &mut RenderScene) -> TextureHandle {
    let mut t = texture(64, ColorSpace::Linear, |u, v| {
        let (x, y) = (u - 0.5, v - 0.5);
        let r = (x * x + y * y).sqrt().max(1e-3);
        let (fx, fy) = (-y / r, x / r);
        let s = (r * 2.0).min(1.0);
        [
            ((0.5 + 0.5 * fx * s) * 255.0) as u8,
            ((0.5 + 0.5 * fy * s) * 255.0) as u8,
            128,
            255,
        ]
    });
    t.mips = Mips::Generate;
    scene.add_texture(t)
}

/// A soft bar across v: a slash's or beam's cross section, in red.
fn bar_mask(scene: &mut RenderScene) -> TextureHandle {
    let mut t = texture(64, ColorSpace::Linear, |u, v| {
        let across = 1.0 - smooth(0.0, 0.5, (v - 0.5).abs());
        let along = smooth(0.0, 0.15, u) * (1.0 - smooth(0.6, 1.0, u));
        let b = (across * along * 255.0) as u8;
        [b, b, b, 255]
    });
    t.mips = Mips::Generate;
    scene.add_texture(t)
}

/// A beam's cross section across v: a narrow hot core in a wide dim glow.
fn core_mask(scene: &mut RenderScene) -> TextureHandle {
    let mut t = texture(64, ColorSpace::Linear, |_, v| {
        let x = (v - 0.5).abs() * 2.0;
        let core = (1.0 - smooth(0.0, 0.35, x)).powi(2);
        let glow = (1.0 - smooth(0.1, 1.0, x)).powi(2);
        let b = ((0.7 * core + 0.3 * glow) * 255.0) as u8;
        [b, b, b, 255]
    });
    t.mips = Mips::Generate;
    scene.add_texture(t)
}

/// A soft ring across v (with polar coordinates, across the radius).
fn ring_mask(scene: &mut RenderScene) -> TextureHandle {
    let mut t = texture(64, ColorSpace::Linear, |_, v| {
        let a = smooth(0.15, 0.55, v) * (1.0 - smooth(0.8, 1.0, v));
        let b = (a * 255.0) as u8;
        [b, b, b, 255]
    });
    t.mips = Mips::Generate;
    scene.add_texture(t)
}

/// A round soft falloff from the centre, in red.
fn round_mask(scene: &mut RenderScene) -> TextureHandle {
    let mut t = texture(64, ColorSpace::Linear, |u, v| {
        let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
        let a = (1.0 - smooth(0.2, 1.0, d)).powi(2);
        let b = (a * 255.0) as u8;
        [b, b, b, 255]
    });
    t.mips = Mips::Generate;
    scene.add_texture(t)
}

/// The hook a material shader can give an effect: bands of custom colour
/// along v, as many as the particle's custom data asks (`effect_custom1`).
fn banded_hook() -> MaterialShader {
    MaterialShader {
        name: "effect-bands".into(),
        code: "fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {
  let bands = max(effect_custom1().x, 1.0);
  let b = step(0.5, fract(h.local.y * bands + effect_random()));
  return vec4<f32>(mix(c.rgb, p.tint.rgb * c.a, b * 0.8), c.a);
}
"
        .into(),
        params: vec![ShaderParam {
            name: "tint".into(),
            kind: ParamKind::Vec4,
            default: [4.0, 0.6, 2.5, 1.0],
        }],
        mode: Default::default(),
    }
}

/// `fx-shrine`: effects about the shrine gate at nightfall (the sun just
/// under the horizon ahead of it), drawn by the effect material
/// (`effect.rs`) and by the plain trail, ribbon and beam paths, after 60
/// ticks. Effect material, each surface one part of it: dissolving fire
/// puffs over the brazier on the right (erosion over life, a ramp); a
/// violet portal filling the gate (polar coordinates, a turning flow map);
/// a blue shield dome over the stone lantern on the left (fresnel rim,
/// scrolling noise); a slash before the gate on the left (a mask and
/// erosion along an arc); a fiery trail looping right of the gate
/// (scrolling noise along it); a green beam rising from the far right
/// plinth (a scrolling noise core); and violet puffs high behind the gate
/// banded by a material hook from their custom data (`effect_custom1`,
/// `EffectValue::Random`). Without an effect material ([`ward`]): a
/// scrolling textured beam barring the gate under its tie beam
/// (`RibbonUv::Tile`, scroll), a lightning arc crackling between its posts'
/// feet (beam segments and jitter), three wisps looping through it
/// trailing light (`Trail` and `TrailStyle` width and colour curves), and
/// a spiral ribbon (`RibbonUv::Stretch`) winding up round the lantern
/// inside the shield.
pub(super) fn fx_shrine(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let rubble = crate::stage::court::court(&mut scene);
    kit::prop(&mut scene, "torii").place(&mut scene, Vec3::new(0.0, 0.0, -2.0), 0.0, 4.2);
    let toro = kit::prop(&mut scene, "toro");
    let fire = crate::stage::court::toro(&mut scene, &toro, LANTERN, 0.5, 1.7);
    // The brazier the fire puffs rise from and the beam's plinth.
    for (at, half) in [(BRAZIER, 0.4), (BEAM_FOOT, 0.3)] {
        let block = scene.add_mesh(kit::block(
            at - Vec3::new(half, 0.0, half),
            at + Vec3::new(half, 0.5, half),
            1.0,
        ));
        scene.add_instance(block, rubble, Mat4::IDENTITY);
    }
    // Nightfall: the sun just under the horizon ahead of the gate.
    crate::stage::light::physical_light_under(&mut scene, Vec3::new(-0.25, -0.012, -0.97));
    // The effects' own light on the court: fire, portal and shield.
    for (at, color, intensity) in [
        (BRAZIER + Vec3::Y * 1.0, Vec3::new(1.0, 0.45, 0.12), 8.0),
        (Vec3::new(0.0, 1.9, -1.6), Vec3::new(0.55, 0.25, 1.0), 10.0),
        (LANTERN + Vec3::Y * 0.9, Vec3::new(0.3, 0.75, 1.0), 6.0),
    ] {
        scene.lighting.lights.push(LightDesc {
            position: at,
            color,
            intensity,
            range: 6.0,
            ..Default::default()
        });
    }
    let noise = noise_texture(&mut scene, 4, 3);
    let fine = noise_texture(&mut scene, 8, 11);
    let flow = swirl_flow(&mut scene);
    let bar = bar_mask(&mut scene);
    let rim = ring_mask(&mut scene);
    let round = round_mask(&mut scene);
    let noise_tex = |texture, tile: f32, scroll: Vec2| EffectTexture {
        texture: Some(texture),
        uv: EffectUv {
            tile: Vec2::splat(tile),
            scroll,
            ..Default::default()
        },
        channel: EffectChannel::Red,
    };
    let fire_ramp = ColorCurve::new(&[
        (0.0, [0.2, 0.01, 0.0, 0.0]),
        (0.35, [0.9, 0.18, 0.02, 0.7]),
        (0.7, [2.0, 0.8, 0.15, 1.0]),
        (1.0, [3.0, 2.2, 1.2, 1.0]),
    ]);
    // 1. Dissolving fire puffs: noise through a ramp, eroded over life.
    let puffs = scene.add_effect_material(EffectMaterial {
        main: noise_tex(noise, 0.6, Vec2::new(0.0, -0.4)),
        ramp: Some(fire_ramp.clone()),
        erosion: Some(Erosion {
            noise: noise_tex(fine, 0.8, Vec2::ZERO),
            amount: EffectValue::Curve(Curve::new(&[(0.0, 0.0), (0.3, 0.15), (1.0, 1.0)])),
            softness: 0.12,
            edge: 0.08,
            edge_color: [3.0, 1.2, 0.3, 1.0],
        }),
        mask: Some(EffectTexture {
            texture: Some(round),
            channel: EffectChannel::Red,
            ..Default::default()
        }),
        intensity: EffectValue::Constant(0.6),
        soft_depth: Some(0.3),
        ..Default::default()
    });
    let puff_emitter = scene.add_emitter(ParticleEmitter {
        max_particles: 64,
        shape: EmitterShape::Sphere {
            radius: 0.25,
            surface: false,
        },
        rate: 9.0,
        lifetime: [1.2, 1.6],
        speed: [0.3, 0.6],
        size: [0.9, 1.3],
        size_over_life: Curve::new(&[(0.0, 0.6), (1.0, 1.2)]),
        color_over_life: ColorCurve::constant([1.0; 4]),
        rotation_degrees: [0.0, 360.0],
        angular_velocity_degrees: [-40.0, 40.0],
        gravity: Vec3::new(0.0, 0.8, 0.0),
        drag: 0.6,
        effect: Some(puffs),
        look: Some(FxLook::EMISSIVE),
        ..Default::default()
    });
    scene.effects.particles.push(ParticleSystem::new(
        1,
        puff_emitter,
        Mat4::from_translation(BRAZIER + Vec3::Y * 0.9),
        5,
        0,
    ));
    // 2. A portal: a disc in polar coordinates, its noise streaming
    // round and in along a swirl flow, through a violet ramp.
    let portal = scene.add_effect_material(EffectMaterial {
        main: EffectTexture {
            texture: Some(noise),
            uv: EffectUv {
                tile: Vec2::new(3.0, 1.0),
                scroll: Vec2::new(0.15, -0.6),
                polar: true,
                ..Default::default()
            },
            channel: EffectChannel::Red,
        },
        ramp: Some(ColorCurve::new(&[
            (0.0, [0.0, 0.0, 0.0, 0.0]),
            (0.4, [0.3, 0.05, 0.9, 0.7]),
            (0.75, [0.9, 0.35, 2.4, 1.0]),
            (1.0, [2.2, 1.8, 3.5, 1.0]),
        ])),
        flow: Some(Flow {
            map: EffectTexture {
                texture: Some(flow),
                ..Default::default()
            },
            strength: 0.08,
            speed: 0.6,
        }),
        mask: Some(EffectTexture {
            texture: Some(rim),
            uv: EffectUv {
                polar: true,
                ..Default::default()
            },
            channel: EffectChannel::Red,
        }),
        double_sided: true,
        ..Default::default()
    });
    let disc = scene.add_mesh(ring(0.0, 1.0, 48, 8, 0.0, std::f32::consts::TAU));
    scene.effects.effect_meshes.push(EffectMesh {
        id: 2,
        mesh: disc,
        material: portal,
        transform: Mat4::from_translation(Vec3::new(0.0, 1.75, -2.0))
            * Mat4::from_scale(Vec3::splat(1.55)),
        life: 0.5,
        seed: 2,
        color: [1.0; 4],
        look: FxLook::EMISSIVE,
        layers: 1,
        hue: 0.0,
        facing: Default::default(),
        layer: None,
        time: None,
        dress: None,
    });
    // 3. A shield dome: a fresnel rim over scrolling hex-ish noise.
    let shield = scene.add_effect_material(EffectMaterial {
        main: noise_tex(fine, 2.0, Vec2::new(0.05, 0.25)),
        fresnel: Some(Fresnel {
            power: 2.5,
            strength: 1.0,
            invert: false,
        }),
        color: [0.4, 1.6, 3.2, 1.0],
        intensity: EffectValue::Constant(1.6),
        double_sided: true,
        ..Default::default()
    });
    let dome = scene.add_mesh(shapes::sphere(32, 20));
    scene.effects.effect_meshes.push(EffectMesh {
        id: 3,
        mesh: dome,
        material: shield,
        transform: Mat4::from_translation(LANTERN) * Mat4::from_scale(Vec3::splat(2.4)),
        life: 0.5,
        seed: 3,
        color: [1.0; 4],
        look: FxLook::EMISSIVE,
        layers: 1,
        hue: 0.0,
        facing: Default::default(),
        layer: None,
        time: None,
        dress: None,
    });
    // 4. A slash: an open arc whose bar mask runs along it, its noise
    // scrolling with the swing and eroding the tail.
    let slash = scene.add_effect_material(EffectMaterial {
        main: noise_tex(noise, 1.0, Vec2::new(-1.5, 0.0)),
        ramp: Some(ColorCurve::new(&[
            (0.0, [0.0, 0.0, 0.0, 0.0]),
            (0.5, [0.5, 1.1, 2.0, 0.9]),
            (1.0, [2.0, 2.8, 3.5, 1.0]),
        ])),
        mask: Some(EffectTexture {
            texture: Some(bar),
            channel: EffectChannel::Red,
            ..Default::default()
        }),
        erosion: Some(Erosion {
            noise: noise_tex(fine, 1.5, Vec2::new(-0.8, 0.0)),
            amount: EffectValue::Constant(0.35),
            softness: 0.2,
            edge: 0.0,
            edge_color: [1.0; 4],
        }),
        double_sided: true,
        ..Default::default()
    });
    let arc = scene.add_mesh(torus(1.0, 0.12, 6, 48, std::f32::consts::PI * 1.2));
    scene.effects.effect_meshes.push(EffectMesh {
        id: 4,
        mesh: arc,
        material: slash,
        transform: Mat4::from_translation(Vec3::new(-2.5, 1.5, 1.0))
            * Mat4::from_rotation_z(-0.4)
            * Mat4::from_scale(Vec3::new(1.0, 1.0, 0.25)),
        life: 0.5,
        seed: 4,
        color: [1.0; 4],
        look: FxLook::EMISSIVE,
        layers: 1,
        hue: 0.0,
        facing: Default::default(),
        layer: None,
        time: None,
        dress: None,
    });
    // 5. A trail through scrolling noise, fading to its tail by a curve.
    let streak = scene.add_effect_material(EffectMaterial {
        main: noise_tex(noise, 1.0, Vec2::new(-2.0, 0.0)),
        ramp: Some(fire_ramp),
        alpha: EffectValue::Curve(Curve::new(&[(0.0, 1.0), (1.0, 0.0)])),
        ..Default::default()
    });
    let style = scene.add_trail_style(TrailStyle {
        lifetime: 0.9,
        min_distance: 0.02,
        width: Curve::new(&[(0.0, 0.5), (1.0, 0.1)]),
        color: ColorCurve::constant([1.0; 4]),
        uv: RibbonUv::Tile { length: 1.5 },
        effect: Some(streak),
        ..Default::default()
    });
    scene.effects.trails.push(Trail {
        id: 5,
        sampling: true,
        style,
        position: effect_trail_at(0),
        drawn: glam::Vec3::ZERO,
        tick: 0,
    });
    // 6. A beam: scrolling noise through a ramp, a mask across it for a
    // hot core in a dim glow; the beam fades its ends itself.
    let core = core_mask(&mut scene);
    let core = scene.add_effect_material(EffectMaterial {
        main: noise_tex(fine, 1.0, Vec2::new(-3.0, 0.0)),
        ramp: Some(ColorCurve::new(&[
            (0.0, [0.3, 1.4, 0.35, 0.7]),
            (0.6, [0.8, 2.8, 0.7, 0.9]),
            (1.0, [3.0, 5.0, 2.4, 1.0]),
        ])),
        mask: Some(EffectTexture {
            texture: Some(core),
            channel: EffectChannel::Red,
            ..Default::default()
        }),
        ..Default::default()
    });
    scene.effects.beams.push(Beam {
        start: BEAM_FOOT + Vec3::Y * 0.5,
        end: BEAM_FOOT + Vec3::Y * 3.4,
        width: 0.5,
        uv: RibbonUv::Tile { length: 1.0 },
        path: og_render::BeamPath {
            segments: 8,
            ..Default::default()
        },
        effect: Some(core),
        ..Default::default()
    });
    // 7. Puffs banded by a material hook from their custom data (a random
    // band count per particle).
    let hook = scene.add_shader(banded_hook());
    let banded = scene.add_effect_material(EffectMaterial {
        color: [0.5, 0.6, 1.4, 1.0],
        custom: {
            let mut c: [[EffectValue; 4]; 2] =
                std::array::from_fn(|_| std::array::from_fn(|_| EffectValue::Constant(0.0)));
            c[0][0] = EffectValue::Random([2.0, 6.0]);
            c
        },
        shader: Some(hook),
        params: {
            let mut p = [[0.0; 4]; og_render::EFFECT_PARAMS];
            p[0] = [2.5, 0.4, 1.2, 1.0];
            p
        },
        ..Default::default()
    });
    let banded_emitter = scene.add_emitter(ParticleEmitter {
        max_particles: 40,
        shape: EmitterShape::Sphere {
            radius: 0.5,
            surface: false,
        },
        rate: 10.0,
        lifetime: [2.0, 2.5],
        speed: [0.1, 0.3],
        size: [0.5, 0.7],
        gravity: Vec3::ZERO,
        effect: Some(banded),
        look: Some(FxLook::EMISSIVE),
        ..Default::default()
    });
    scene.effects.particles.push(ParticleSystem::new(
        7,
        banded_emitter,
        Mat4::from_translation(Vec3::new(1.6, 3.9, -3.2)),
        7,
        0,
    ));
    ward(&mut scene, fire);
    scene.frame.camera = Camera {
        position: Vec3::new(0.2, 1.8, 10.5),
        target: Vec3::new(0.2, 1.9, -1.0),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    g.frames = 60;
    g.update = Some(shrine_update);
    Ok(())
}

/// Where the stone lantern under the shield, the brazier and the beam's
/// plinth stand.
const LANTERN: Vec3 = Vec3::new(-4.6, 0.0, -0.4);
const BRAZIER: Vec3 = Vec3::new(3.1, 0.0, 1.4);
const BEAM_FOOT: Vec3 = Vec3::new(5.0, 0.0, -0.8);

/// Where the effect trail's head is at `tick`: a figure of eight.
fn effect_trail_at(tick: u64) -> Vec3 {
    let t = tick as f32 / 60.0 * 2.2;
    Vec3::new(2.6 + t.sin() * 0.7, 2.6 + (t * 2.0).sin() * 0.5, 0.2)
}

/// Steps the scene's clocks and moves the effect trail's head and the
/// wisps.
fn shrine_update(scene: &mut RenderScene, frame: u32) {
    let tick = frame as u64;
    tick_all(scene, tick);
    scene.effects.trails[0].position = effect_trail_at(tick);
    move_wisps(scene, tick);
}

/// The wisps' colours.
const WISPS: [[f32; 3]; 3] = [[1.0, 0.45, 0.15], [0.25, 0.8, 1.0], [0.7, 1.0, 0.35]];

/// Where wisp `i` is at `tick`: loops through the gate, tilted so each
/// passes in front of a post and behind the other.
fn wisp(i: usize, tick: u64) -> Vec3 {
    let t = tick as f32 / 60.0;
    let a = t * (1.5 + i as f32 * 0.3) + i as f32 * 2.1;
    let r = 1.3 + i as f32 * 0.35;
    Vec3::new(
        a.cos() * r,
        1.5 + (t * 1.7 + i as f32 * 1.3).sin() * 0.6 + a.sin() * 0.25,
        -2.0 + a.sin() * r * 0.8,
    )
}

/// The ward on the gate, drawn without an effect material: a scrolling
/// beam barring it under its tie beam, a lightning arc between its posts'
/// feet, the spiral ribbon round the lantern lit at `fire`, and the three
/// wisps with their trails, orbs and lights (the last trails, instances
/// and lights of the scene, which [`shrine_update`] moves).
fn ward(scene: &mut RenderScene, fire: Vec3) {
    let beam_tex = beam_texture(scene);
    scene.effects.beams.push(Beam {
        start: Vec3::new(-1.9, 3.0, -1.8),
        end: Vec3::new(1.9, 3.0, -1.8),
        width: 0.3,
        color: [1.2, 3.2, 6.4, 1.0],
        texture: Some(beam_tex),
        uv: RibbonUv::Tile { length: 1.0 / 1.4 },
        scroll: 1.6,
        ..Default::default()
    });
    scene.effects.beams.push(Beam {
        start: Vec3::new(-1.9, 0.4, -1.8),
        end: Vec3::new(1.9, 0.4, -1.8),
        width: 0.05,
        color: [8.0, 7.0, 14.0, 1.0],
        path: og_render::BeamPath {
            segments: 28,
            jitter: 0.22,
            ..Default::default()
        },
        seed: 9,
        ..Default::default()
    });
    // The ward's glow on the posts and the flags.
    scene.lighting.lights.push(LightDesc {
        position: Vec3::new(0.0, 2.3, -1.6),
        color: Vec3::new(0.35, 0.7, 1.0),
        intensity: 14.0,
        range: 7.0,
        ..Default::default()
    });
    // The spiral ribbon, rising and widening round the lantern.
    let points = (0..72)
        .map(|k| {
            let f = k as f32 / 71.0;
            let a = f * std::f32::consts::TAU * 2.5;
            let r = 0.55 + 0.15 * f;
            RibbonPoint {
                axis: Vec3::ZERO,
                position: fire.with_y(0.15 + f * 2.9) + Vec3::new(a.cos() * r, 0.0, a.sin() * r),
                width: 0.04 + 0.16 * f,
                color: [
                    2.4 - 1.4 * f,
                    1.1 - 0.3 * f,
                    0.3 + 1.2 * f,
                    0.9 * (1.0 - f * f),
                ],
            }
        })
        .collect();
    scene.effects.ribbons.push(Ribbon {
        points,
        texture: None,
        uv: RibbonUv::Stretch,
        look: FxLook::EMISSIVE,
        effect: None,
    });
    // The lantern's own flame.
    scene.lighting.lights.push(LightDesc {
        position: fire,
        color: Vec3::new(1.0, 0.6, 0.3),
        intensity: 6.0,
        range: 5.0,
        ..Default::default()
    });
    let orb = scene.add_mesh(shapes::sphere(16, 12));
    for (i, c) in WISPS.iter().enumerate() {
        let style = scene.add_trail_style(TrailStyle {
            lifetime: 1.1,
            min_distance: 0.02,
            width: Curve::new(&[(0.0, 0.2), (1.0, 0.0)]),
            color: ColorCurve::new(&[
                (0.0, [c[0] * 4.0, c[1] * 4.0, c[2] * 4.0, 1.0]),
                (1.0, [c[0], c[1], c[2], 0.0]),
            ]),
            ..Default::default()
        });
        scene.effects.trails.push(Trail {
            id: 10 + i as u64,
            sampling: true,
            style,
            position: wisp(i, 0),
            drawn: Vec3::ZERO,
            tick: 0,
        });
    }
    for (i, c) in WISPS.iter().enumerate() {
        let m = scene.add_material(Material {
            base_color: [0.0, 0.0, 0.0, 1.0],
            emissive: [c[0] * 8.0, c[1] * 8.0, c[2] * 8.0],
            ..Default::default()
        });
        scene.add_instance(orb, m, Mat4::IDENTITY);
        scene.lighting.lights.push(LightDesc {
            position: wisp(i, 0),
            color: Vec3::from(*c),
            intensity: 5.0,
            range: 4.5,
            ..Default::default()
        });
    }
    move_wisps(scene, 0);
}

/// Moves the wisps, their orbs and their lights to `tick`.
fn move_wisps(scene: &mut RenderScene, tick: u64) {
    let n = WISPS.len();
    let (trails, orbs, lights) = (
        scene.effects.trails.len() - n,
        scene.objects.instances.len() - n,
        scene.lighting.lights.len() - n,
    );
    for i in 0..n {
        let p = wisp(i, tick);
        scene.effects.trails[trails + i].position = p;
        scene.objects.instances[orbs + i].transform =
            Mat4::from_translation(p) * Mat4::from_scale(Vec3::splat(0.16));
        scene.lighting.lights[lights + i].position = p;
    }
}
