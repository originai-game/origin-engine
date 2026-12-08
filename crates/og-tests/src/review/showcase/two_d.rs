//! `showcase-2d`: Art-directed 2D lit pixel-action subterranean sanctum visual
//! benchmark — multi-layer parallax cavern depth behind arched lancet openings
//! and a vaulted skylight breach, mossy stone tile platforms and carved
//! pillars, warm flickering 2D soft-shadow wall torches, a cool moonlight
//! spotlight shaft from above, grounded hero and enemy pixel-art sprites,
//! normal-mapped crates, glowing ember/flame/mote particles, and a crisp
//! screen-space pixel-action HUD overlay.

use crate::harness::compare::Tolerance;
use crate::registry::GfxScene;
use crate::stage::clock::tick_all;
use crate::stage::sprites::{crate_normals, crate_texture};
use crate::stage::textures::{flame_sheet, smooth, spark_texture, texture};
use glam::{Mat4, Vec2, Vec3};
use og_render::{
    Background, Camera, ColorCurve, ColorSpace, Curve, EmitterShape, FxLook, Glow, Light2d,
    Light2dKind, Lighting2d, Occluder2d, Overlay, ParticleEmitter, ParticleNoise, ParticleRender,
    ParticleSystem, RenderScene, SheetMode, Sprite, SpriteBlend, SpriteFx, SpriteSheet, Text,
    TextureHandle, TileChunk, TileLayer, TileQuad, UiMode, UiShape,
};
use std::sync::Arc;

const FLOOR_Y: f32 = -6.0;
const LEDGE_Y: f32 = -1.0;
const DAIS_Y: f32 = -5.2;

/// Loads a nearest-filtered pixel-art sprite from `assets/sprites2d/` and its aspect ratio.
fn painted(scene: &mut RenderScene, name: &str) -> (TextureHandle, f32) {
    let rel = format!("sprites2d/{name}.png");
    let tex = crate::stage::kit::picture(scene, &rel, true);
    let img = image::load_from_memory(&crate::stage::assets::asset(&rel).expect("2D sprite"))
        .expect("2D sprite");
    (tex, img.width() as f32 / img.height() as f32)
}

/// Stands a painted pixel-art sprite grounded on `foot` (`anchor = (0.5, 0.0)`), returning its index.
fn stand_painted(
    scene: &mut RenderScene,
    name: &str,
    foot: Vec2,
    height: f32,
    layer: i32,
    flip_x: bool,
    color: [f32; 4],
) -> u32 {
    let (tex, aspect) = painted(scene, name);
    let idx = scene.sprite.sprites.len() as u32;
    scene.add_sprite(Sprite {
        texture: Some(tex),
        position: foot.extend(0.0),
        size: Vec2::new(height * aspect, height),
        anchor: Vec2::new(0.5, 0.0),
        uv_rect: if flip_x {
            [1.0, 0.0, 0.0, 1.0]
        } else {
            [0.0, 0.0, 1.0, 1.0]
        },
        color,
        layer,
        ..Default::default()
    });
    idx
}

/// Fills `[min, max]` with square dressed-stone sprites of approximate edge `block`.
fn blocks(
    scene: &mut RenderScene,
    tex: TextureHandle,
    min: Vec2,
    max: Vec2,
    block: f32,
    color: [f32; 4],
    layer: i32,
) {
    let span = max - min;
    let (nx, ny) = (
        (span.x / block).round().max(1.0),
        (span.y / block).round().max(1.0),
    );
    let size = Vec2::new(span.x / nx, span.y / ny);
    for j in 0..ny as i32 {
        for i in 0..nx as i32 {
            scene.add_sprite(Sprite {
                texture: Some(tex),
                position: (min + size * (Vec2::new(i as f32, j as f32) + 0.5)).extend(0.0),
                size,
                color,
                layer,
                ..Default::default()
            });
        }
    }
}

/// Builds a 32x18 tile layer from `sprites2d/cave-tiles.png` (4 tiles across) centred on origin.
fn cave_layer(
    texture: TextureHandle,
    layer: i32,
    lit: bool,
    cell: impl Fn(i32, i32) -> Option<u32>,
) -> TileLayer {
    let mut quads = Vec::new();
    for y in 0..18 {
        for x in 0..32 {
            if let Some(t) = cell(x, y) {
                let u = t as f32 * 0.25;
                quads.push(TileQuad {
                    min: Vec2::new(x as f32, y as f32),
                    size: Vec2::ONE,
                    uv: [u, 0.0, u + 0.25, 1.0],
                    diagonal: false,
                });
            }
        }
    }
    TileLayer {
        texture,
        chunks: Arc::new(vec![Arc::new(TileChunk {
            min: Vec2::ZERO,
            max: Vec2::new(32.0, 18.0),
            quads,
            animated: Vec::new(),
        })]),
        origin: Vec3::new(-16.0, -9.0, 0.0),
        axes: [Vec3::X, Vec3::Y],
        layer,
        color: [1.0; 4],
        repeat: [None, None],
        time: 0.0,
        lit,
        light_mask: 1,
    }
}

/// Procedural parallax silhouette layer of distant subterranean arches & stalactites.
fn parallax_arches_texture(scene: &mut RenderScene) -> TextureHandle {
    scene.add_texture(texture(256, ColorSpace::Srgb, |u, v| {
        let arch_u = (u * 5.0).fract() - 0.5;
        let pillar = arch_u.abs() > 0.34;
        let arch_top = v < 0.36 - (0.34 * 0.34 - arch_u * arch_u).max(0.0).sqrt() * 0.65;
        let stalactite = v < 0.14 + 0.12 * ((u * 29.0).sin() * 0.5 + 0.5).powi(3);
        let floor = v > 0.84;
        if pillar || arch_top || stalactite || floor {
            let depth = 0.55 + 0.45 * (1.0 - v);
            [
                (18.0 * depth) as u8,
                (24.0 * depth) as u8,
                (42.0 * depth) as u8,
                225,
            ]
        } else {
            let mist = smooth(0.15, 0.9, v) * 0.42;
            [28, 46, 78, (mist * 255.0) as u8]
        }
    }))
}

/// Soft additive cool-moonlight shaft gradient descending from the ceiling breach.
fn moonbeam_texture(scene: &mut RenderScene) -> TextureHandle {
    scene.add_texture(texture(128, ColorSpace::Srgb, |u, v| {
        let half_w = 0.22 + 0.26 * v;
        let across = 1.0 - smooth(half_w * 0.3, half_w, (u - 0.5).abs());
        let along = smooth(0.0, 0.12, v) * (1.0 - smooth(0.75, 1.0, v));
        let ray = 0.72 + 0.28 * ((u * 18.0 + v * 2.5).sin() * 0.5 + 0.5);
        let a = (across * along * ray).clamp(0.0, 1.0);
        [155, 205, 255, (a * 255.0) as u8]
    }))
}

/// Builds the multi-layer parallax cavern backdrop, masonry walls, platforms & pillars.
fn build_sanctum_architecture(scene: &mut RenderScene) {
    // Unlit parallax depth layers visible through skylight breach & lancet windows.
    let backdrop = crate::stage::kit::picture(scene, "sprites2d/cistern.jpg", false);
    let arches = parallax_arches_texture(scene);
    for (tex, pos, size, color, layer) in [
        (
            backdrop,
            Vec3::new(0.0, 0.2, 0.0),
            Vec2::new(28.0, 16.0),
            [0.16, 0.22, 0.36, 1.0],
            -25,
        ),
        (
            arches,
            Vec3::new(0.6, 0.8, 0.0),
            Vec2::new(26.0, 14.5),
            [0.75, 0.85, 1.0, 0.9],
            -23,
        ),
    ] {
        scene.add_sprite(Sprite {
            texture: Some(tex),
            position: pos,
            size,
            color,
            layer,
            ..Default::default()
        });
    }

    let tiles = crate::stage::kit::picture(scene, "sprites2d/cave-tiles.png", true);
    let skylight = |x: i32, y: i32| (13..19).contains(&x) && y >= 11;
    let lancet =
        |x: i32, y: i32| ((5..8).contains(&x) || (24..27).contains(&x)) && (11..14).contains(&y);
    let rock = |x: i32, y: i32| {
        y < 3
            || !(2..30).contains(&x)
            || (y >= 15 && !(13..19).contains(&x))
            || (y == 7 && ((3..10).contains(&x) || (22..29).contains(&x)))
    };

    let mut sky = cave_layer(tiles, -22, false, |x, y| {
        (skylight(x, y) && y >= 14).then_some(3)
    });
    sky.color = [0.22, 0.32, 0.56, 1.0];
    scene.sprite.tile_layers.push(sky);
    scene
        .sprite
        .tile_layers
        .push(cave_layer(tiles, -20, true, |x, y| {
            (!skylight(x, y) && !lancet(x, y) && !rock(x, y)).then_some(2)
        }));
    scene
        .sprite
        .tile_layers
        .push(cave_layer(tiles, -19, true, |x, y| {
            rock(x, y).then(|| if rock(x, y + 1) || y >= 15 { 0 } else { 1 })
        }));

    // Dressed-stone pillars, window lintels, and central stepped sanctum dais.
    let stone = crate::stage::kit::picture(scene, "sprites2d/vault-block.png", true);
    for (min, max) in [
        (Vec2::new(-6.9, FLOOR_Y), Vec2::new(-5.9, -2.0)),
        (Vec2::new(5.9, FLOOR_Y), Vec2::new(6.9, -2.0)),
        (Vec2::new(-6.8, LEDGE_Y), Vec2::new(-6.0, 2.2)),
        (Vec2::new(6.0, LEDGE_Y), Vec2::new(6.8, 2.2)),
        (Vec2::new(-3.2, FLOOR_Y), Vec2::new(3.2, -5.6)),
        (Vec2::new(-2.2, -5.6), Vec2::new(2.2, DAIS_Y)),
    ] {
        blocks(scene, stone, min, max, 0.8, [0.72, 0.71, 0.74, 1.0], -18);
    }
    for cx in [-9.5_f32, 9.5] {
        for (pos, size) in [
            (Vec2::new(cx, 5.12), Vec2::new(3.5, 0.28)),
            (Vec2::new(cx, 1.88), Vec2::new(3.7, 0.32)),
            (Vec2::new(cx - 1.62, 3.5), Vec2::new(0.28, 3.3)),
            (Vec2::new(cx + 1.62, 3.5), Vec2::new(0.28, 3.3)),
        ] {
            scene.add_sprite(Sprite {
                texture: Some(stone),
                position: pos.extend(0.0),
                size,
                color: [0.64, 0.63, 0.66, 1.0],
                layer: -18,
                ..Default::default()
            });
        }
    }

    // Matching 2D light occluders for pillars, platforms and stepped dais.
    let dais_pts = [
        (-3.2, -0.4),
        (3.2, -0.4),
        (3.2, 0.0),
        (2.2, 0.0),
        (2.2, 0.4),
        (-2.2, 0.4),
        (-2.2, 0.0),
        (-3.2, 0.0),
    ]
    .map(|(x, y)| Vec2::new(x, y));
    scene.sprite.occluders_2d.extend([
        Occluder2d {
            center: Vec2::new(-6.4, -4.0),
            half_size: Vec2::new(0.48, 2.0),
            ..Default::default()
        },
        Occluder2d {
            center: Vec2::new(6.4, -4.0),
            half_size: Vec2::new(0.48, 2.0),
            ..Default::default()
        },
        Occluder2d {
            center: Vec2::new(-6.4, 0.6),
            half_size: Vec2::new(0.38, 1.55),
            ..Default::default()
        },
        Occluder2d {
            center: Vec2::new(6.4, 0.6),
            half_size: Vec2::new(0.38, 1.55),
            ..Default::default()
        },
        Occluder2d {
            center: Vec2::new(-9.5, -1.5),
            half_size: Vec2::new(3.5, 0.48),
            ..Default::default()
        },
        Occluder2d {
            center: Vec2::new(9.5, -1.5),
            half_size: Vec2::new(3.5, 0.48),
            ..Default::default()
        },
        Occluder2d::polygon(Vec2::new(0.0, -5.6), 0.0, &dais_pts),
    ]);
}

/// Places grounded hero, rival enemies, sanctum props, torches & normal-mapped crates.
fn populate_sanctum(scene: &mut RenderScene) -> [Vec2; 3] {
    stand_painted(
        scene,
        "hero-knight",
        Vec2::new(-3.6, FLOOR_Y),
        2.35,
        -16,
        false,
        [1.0; 4],
    );
    let mage = stand_painted(
        scene,
        "hero-mage",
        Vec2::new(3.7, FLOOR_Y),
        2.40,
        -16,
        true,
        [0.96, 0.58, 0.78, 1.0],
    );
    scene.sprite.sprite_fx.push(SpriteFx {
        sprite: mage,
        glow: 0.42,
        ..Default::default()
    });
    stand_painted(
        scene,
        "hero-ranger",
        Vec2::new(7.7, LEDGE_Y),
        1.92,
        -16,
        true,
        [0.88, 0.66, 0.74, 1.0],
    );

    let crystal = stand_painted(
        scene,
        "crystal",
        Vec2::new(10.3, LEDGE_Y),
        1.48,
        -17,
        false,
        [1.0; 4],
    );
    scene.sprite.sprite_fx.push(SpriteFx {
        sprite: crystal,
        glow: 1.45,
        ..Default::default()
    });
    stand_painted(
        scene,
        "chest",
        Vec2::new(-10.6, LEDGE_Y),
        1.35,
        -17,
        false,
        [1.0; 4],
    );
    stand_painted(
        scene,
        "cauldron",
        Vec2::new(0.0, DAIS_Y),
        1.25,
        -17,
        false,
        [1.0; 4],
    );

    // Normal-mapped supply crates casting 2D shadows from their sprites.
    let crate_tex = crate_texture(scene);
    let normals = crate_normals(scene);
    scene.set_texture_normal(crate_tex, Some(normals));
    for (center, size) in [
        (Vec2::new(-11.4, FLOOR_Y + 0.55), 1.1),
        (Vec2::new(11.1, FLOOR_Y + 0.5), 1.0),
    ] {
        let s = Sprite {
            texture: Some(crate_tex),
            position: center.extend(0.0),
            size: Vec2::splat(size),
            layer: -16,
            ..Default::default()
        };
        scene
            .sprite
            .occluders_2d
            .push(Occluder2d::from_sprite(&s, 0.03));
        scene.add_sprite(s);
    }

    let mounts = [
        Vec2::new(-9.4, -4.7),
        Vec2::new(-8.2, 0.2),
        Vec2::new(9.3, -4.7),
    ];
    for &p in &mounts {
        stand_painted(scene, "torch", p, 1.45, -17, false, [1.0; 4]);
    }
    mounts.map(|p| p + Vec2::new(0.0, 1.32))
}

/// Adds flickering torch flames, rising glowing embers, moonlight shaft & drifting motes.
fn add_sanctum_lighting_and_fx(scene: &mut RenderScene, torch_tips: [Vec2; 3]) {
    scene.sprite.lighting_2d = Some(Lighting2d {
        ambient: Vec3::new(0.035, 0.045, 0.078),
        min_layer: -20,
        max_layer: 99,
        resolution: 0.75,
        shadow_angles: 1024,
    });
    let pt = |position, color, intensity, radius, falloff, source_radius| Light2d {
        position,
        color,
        intensity,
        radius,
        falloff,
        source_radius,
        ..Default::default()
    };
    for (i, &tip) in torch_tips.iter().enumerate() {
        scene.sprite.lights_2d.push(pt(
            tip,
            Vec3::new(1.0, 0.58, 0.24),
            if i == 1 { 1.45 } else { 1.85 },
            if i == 1 { 8.5 } else { 11.2 },
            1.65,
            0.28,
        ));
    }
    scene.sprite.lights_2d.extend([
        Light2d {
            position: Vec2::new(-0.2, 6.4),
            color: Vec3::new(0.55, 0.80, 1.0),
            intensity: 2.35,
            radius: 18.5,
            falloff: 1.05,
            source_radius: 0.35,
            kind: Light2dKind::Spot,
            direction: Vec2::new(0.08, -1.0).normalize(),
            inner_angle: 0.26,
            outer_angle: 0.54,
            ..Default::default()
        },
        pt(
            Vec2::new(10.3, 0.15),
            Vec3::new(0.32, 0.82, 1.0),
            1.45,
            6.8,
            1.5,
            0.16,
        ),
        pt(
            Vec2::new(0.0, DAIS_Y + 1.15),
            Vec3::new(1.0, 0.66, 0.30),
            1.15,
            5.8,
            1.8,
            0.18,
        ),
    ]);

    // Soft additive moonlight beam card descending through the central shaft.
    let beam_tex = moonbeam_texture(scene);
    let beam_idx = scene.sprite.sprites.len() as u32;
    scene.add_sprite(Sprite {
        texture: Some(beam_tex),
        position: Vec3::new(0.25, 0.8, 0.0),
        size: Vec2::new(7.4, 13.0),
        rotation: -0.07,
        color: [0.42, 0.72, 1.0, 0.34],
        layer: -12,
        ..Default::default()
    });
    scene.sprite.sprite_fx.push(SpriteFx {
        sprite: beam_idx,
        blend: SpriteBlend::Additive,
        ..Default::default()
    });

    // Flipbook torch flames & rising ember sparks.
    let flame = flame_sheet(scene);
    let flame_emitter = scene.add_emitter(ParticleEmitter {
        max_particles: 96,
        shape: EmitterShape::Cone {
            angle_degrees: 12.0,
            radius: 0.08,
        },
        rate: 52.0,
        lifetime: [0.45, 0.75],
        speed: [0.45, 0.8],
        size: [0.34, 0.50],
        size_over_life: Curve::new(&[(0.0, 0.7), (0.3, 1.0), (1.0, 0.25)]),
        color_over_life: ColorCurve::new(&[
            (0.0, [1.0, 1.0, 1.0, 0.0]),
            (0.18, [1.0, 1.0, 1.0, 1.0]),
            (1.0, [1.0, 0.45, 0.16, 0.0]),
        ]),
        color: [1.6, 1.25, 0.95, 1.0],
        gravity: Vec3::new(0.0, 1.1, 0.0),
        noise: ParticleNoise {
            strength: 0.9,
            frequency: 2.0,
            scroll: 1.0,
        },
        texture: Some(flame),
        sheet: SpriteSheet {
            columns: 4,
            rows: 4,
            frames: 16,
            mode: SheetMode::OverLife { cycles: 1.0 },
            blend: false,
        },
        render: ParticleRender::Sprite { layer: -14 },
        look: Some(FxLook::EMISSIVE),
        ..Default::default()
    });
    let spark = spark_texture(scene);
    let ember_emitter = scene.add_emitter(ParticleEmitter {
        max_particles: 120,
        shape: EmitterShape::Sphere {
            radius: 0.38,
            surface: false,
        },
        rate: 28.0,
        lifetime: [1.4, 2.4],
        speed: [0.35, 0.95],
        size: [0.09, 0.16],
        size_over_life: Curve::new(&[(0.0, 0.4), (0.35, 1.0), (1.0, 0.0)]),
        color_over_life: ColorCurve::new(&[
            (0.0, [1.0, 0.85, 0.45, 1.0]),
            (0.6, [1.0, 0.45, 0.12, 0.9]),
            (1.0, [0.9, 0.2, 0.05, 0.0]),
        ]),
        color: [2.2, 1.2, 0.45, 1.0],
        gravity: Vec3::new(0.0, 0.85, 0.0),
        noise: ParticleNoise {
            strength: 1.4,
            frequency: 1.2,
            scroll: 0.6,
        },
        texture: Some(spark),
        render: ParticleRender::Sprite { layer: -13 },
        look: Some(FxLook::EMISSIVE),
        ..Default::default()
    });
    for (i, &tip) in torch_tips.iter().enumerate() {
        let id = (i + 1) as u64;
        scene.effects.particles.push(ParticleSystem::new(
            id,
            flame_emitter,
            Mat4::from_translation(tip.extend(0.0)),
            id * 3,
            0,
        ));
    }
    scene.effects.particles.push(ParticleSystem::new(
        4,
        ember_emitter,
        Mat4::from_translation(Vec3::new(0.0, DAIS_Y + 0.9, 0.0)),
        17,
        0,
    ));
    scene.effects.particles.push(ParticleSystem::new(
        5,
        ember_emitter,
        Mat4::from_translation(torch_tips[0].extend(0.0)),
        23,
        0,
    ));
    scene.effects.particles.push(ParticleSystem::new(
        6,
        ember_emitter,
        Mat4::from_translation(torch_tips[2].extend(0.0)),
        29,
        0,
    ));

    // Cool glowing moonlight & crystal motes drifting through the sanctum air.
    let mote_emitter = scene.add_emitter(ParticleEmitter {
        max_particles: 80,
        shape: EmitterShape::Sphere {
            radius: 2.2,
            surface: false,
        },
        rate: 22.0,
        lifetime: [2.0, 3.2],
        speed: [0.08, 0.24],
        size: [0.07, 0.14],
        size_over_life: Curve::new(&[(0.0, 0.0), (0.3, 1.0), (1.0, 0.0)]),
        color: [0.45, 0.88, 1.75, 1.0],
        gravity: Vec3::new(0.0, 0.14, 0.0),
        render: ParticleRender::Sprite { layer: -13 },
        look: Some(FxLook::EMISSIVE),
        ..Default::default()
    });
    scene.effects.particles.push(ParticleSystem::new(
        7,
        mote_emitter,
        Mat4::from_translation(Vec3::new(0.1, 0.6, 0.0)),
        31,
        0,
    ));
    scene.effects.particles.push(ParticleSystem::new(
        8,
        mote_emitter,
        Mat4::from_translation(Vec3::new(10.3, 0.2, 0.0)),
        37,
        0,
    ));
    scene.look.post.glow = Some(Glow::default());
}

/// Adds the crisp screen-space pixel-action HUD overlay (vitals, zone plate, loot & boss bar).
fn add_sanctum_hud(scene: &mut RenderScene) -> Result<(), String> {
    let font = crate::stage::text::load_font(scene)?;
    let (crystal_tex, crystal_aspect) = painted(scene, "crystal");
    let mut o = Overlay::new(1280.0, 720.0, 0.0);

    let bg = [0.025, 0.032, 0.055, 0.86];
    let gold_border = [0.78, 0.64, 0.36, 0.72];
    let track = [0.07, 0.08, 0.12, 0.95];

    let rect = |o: &mut Overlay, r: [f32; 4], radius: f32, color: [f32; 4], layer: i32| {
        let mut s = UiShape::rect(r, radius, color);
        s.layer = layer;
        o.ui.shapes.push(s);
    };
    let panel = |o: &mut Overlay, r: [f32; 4], radius: f32, border: [f32; 4], layer: i32| {
        rect(o, r, radius, bg, layer);
        let mut stroke = UiShape::rect(r, radius, border);
        stroke.mode = UiMode::Stroke(og_render::UiStroke {
            width: 1.5,
            ..Default::default()
        });
        stroke.layer = layer + 1;
        o.ui.shapes.push(stroke);
    };
    let text = |s: &str, x: f32, y: f32, size: f32, color: [f32; 4], layer: i32| Text {
        position: Vec3::new(x, y, 0.0),
        size,
        color,
        layer,
        ..font.text(s)
    };

    // Top-left hero vitals panel (HP + Mana).
    panel(&mut o, [24.0, 22.0, 286.0, 88.0], 8.0, gold_border, 0);
    o.texts.push(text(
        "KNIGHT  ·  LV 14",
        42.0,
        46.0,
        15.0,
        [0.96, 0.90, 0.74, 1.0],
        2,
    ));
    o.texts.push(text(
        "88/100",
        242.0,
        46.0,
        14.0,
        [0.85, 0.88, 0.95, 0.9],
        2,
    ));
    rect(&mut o, [42.0, 56.0, 250.0, 14.0], 5.0, track, 2);
    rect(
        &mut o,
        [42.0, 56.0, 220.0, 14.0],
        5.0,
        [0.86, 0.20, 0.22, 1.0],
        3,
    );
    rect(&mut o, [42.0, 78.0, 250.0, 10.0], 4.0, track, 2);
    rect(
        &mut o,
        [42.0, 78.0, 198.0, 10.0],
        4.0,
        [0.24, 0.64, 0.98, 1.0],
        3,
    );

    // Top-center zone plate.
    panel(
        &mut o,
        [462.0, 22.0, 356.0, 40.0],
        18.0,
        [0.46, 0.66, 0.92, 0.55],
        0,
    );
    o.texts.push(text(
        "SUNKEN SANCTUM  ·  DEPTH III",
        516.0,
        48.0,
        15.0,
        [0.86, 0.93, 1.0, 0.95],
        2,
    ));

    // Top-right relic counter with pixel-art crystal icon.
    panel(&mut o, [1048.0, 22.0, 208.0, 58.0], 8.0, gold_border, 0);
    o.sprites.push(Sprite {
        texture: Some(crystal_tex),
        position: Vec3::new(1066.0, 31.0, 0.0),
        size: Vec2::new(38.0 * crystal_aspect, 38.0),
        anchor: Vec2::ZERO,
        layer: 2,
        ..Default::default()
    });
    o.texts
        .push(text("x 14", 1110.0, 58.0, 20.0, [0.62, 0.92, 1.0, 1.0], 2));
    o.texts
        .push(text("2,480", 1178.0, 58.0, 18.0, [1.0, 0.84, 0.36, 1.0], 2));

    // Compact bottom-center boss encounter gauge.
    panel(
        &mut o,
        [390.0, 650.0, 500.0, 48.0],
        8.0,
        [0.84, 0.28, 0.36, 0.72],
        0,
    );
    o.texts.push(text(
        "SANCTUM WARDEN",
        574.0,
        669.0,
        13.0,
        [0.98, 0.84, 0.86, 0.95],
        2,
    ));
    rect(&mut o, [410.0, 678.0, 460.0, 10.0], 4.0, track, 2);
    rect(
        &mut o,
        [410.0, 678.0, 312.0, 10.0],
        4.0,
        [0.84, 0.16, 0.32, 1.0],
        3,
    );

    scene.ui.overlay = Some(o);
    Ok(())
}

/// Builds the 2D lit pixel-action subterranean sanctum showcase (`showcase-2d`).
pub(super) fn showcase_2d(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();

    build_sanctum_architecture(&mut scene);
    let torch_tips = populate_sanctum(&mut scene);
    add_sanctum_lighting_and_fx(&mut scene, torch_tips);
    add_sanctum_hud(&mut scene)?;

    scene.frame.camera = Camera::orthographic_2d(Vec2::new(0.0, -0.5), 14.0);
    scene.flat();
    scene.lighting.environment.background = Background::Color(Vec3::new(0.015, 0.02, 0.035));

    g.scene = scene;
    g.frames = 60;
    g.update = Some(update);
    g.cross_tolerance = Tolerance {
        channel: 32,
        max_outlier_fraction: 0.042,
        rmse: 0.046,
        ..Tolerance::CROSS_PLATFORM
    };
    Ok(())
}

fn update(scene: &mut RenderScene, frame: u32) {
    tick_all(scene, frame as u64);
    let t = frame as f32 / 60.0;
    for (i, base) in [1.85_f32, 1.45, 1.85].into_iter().enumerate() {
        if let Some(l) = scene.sprite.lights_2d.get_mut(i) {
            let phase = t * (9.5 + i as f32 * 2.1) + i as f32 * 1.7;
            l.intensity = base + 0.14 * phase.sin() + 0.06 * (phase * 2.3).cos();
        }
    }
}
