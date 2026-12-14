//! `2d-lights`: 2D lighting over a lit tilemap, with every 2D light kind,
//! occluder shape and lit sprite effect in one frame.

use super::set::{blocks, stand_painted};
use super::sprites::coin_frame;
use crate::harness::compare::Tolerance;
use crate::registry::GfxScene;
use crate::stage::sprites::{crate_normals, crate_texture};
use glam::{Mat4, Vec2, Vec3};
use og_render::{
    Background, Camera, ColorCurve, Curve, EmitterShape, FxLook, Glow, Light2d, Light2dKind,
    Lighting2d, Occluder2d, ParticleEmitter, ParticleNoise, ParticleRender, ParticleSystem,
    RenderScene, SheetMode, Sprite, SpriteFx, SpriteSheet, Text, TextureFilter, TextureHandle,
    TileChunk, TileLayer, TileQuad,
};
use std::sync::Arc;

/// One tile layer of 1-unit cells: `cell(x, y)` (x right, y up from the
/// bottom-left of a 32 x 18 map centred on the origin) is a tile of the
/// cave's atlas (`sprites2d/cave-tiles.png`: four 40 px pixel-art tiles,
/// rock, rock with a mossy top, the brick back wall and the night sky) or
/// none.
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

/// 2D lighting end to end in a dark cave drawn as a tilemap (painted pixel
/// art, `assets/sprites2d`): rock, a brick back wall and a ledge in three
/// tile layers inside `Lighting2d`'s range, an ambient of 0.04.
/// - Left: a torch on the wall, a point light casting soft shadows
///   (`source_radius`), its flames 2D sprite particles from a flipbook
///   sheet that glow; the pillar's box occluder throws its shadow across
///   the back wall to the right. Above it a window shows the night sky
///   through the wall: its tile layer is in the lit range but `lit` false,
///   so it keeps its authored colour.
/// - Left of the pillar: the ranger, a lit sprite, hit (a white
///   `SpriteFx::flash`).
/// - Right of the pillar, under a spot light (`Light2dKind::Spot`) falling
///   from a crack in the ceiling above the pillar: a stair of stone blocks whose shadow is
///   a concave polygon occluder (`Occluder2d::polygon`), and two crates
///   with a normal map (their frames and braces lit from above, the
///   light's height) casting from their sprites (`Occluder2d::
///   from_sprite`); glowing coins on the stair and the floor, one under
///   the larger crate whose glow still shows (the order-independent glow
///   buffer).
/// - Right: a crystal on the ledge under its own cold point light, magic
///   motes round it (untextured soft-dot 2D particles that glow); the
///   ledge's box occluder shades the floor below.
/// - Top left: an unlit label, its layer above the lit range.
///
/// Its frame is the particles 60 ticks on. Held at the compatibility tier
/// to its own frame, and at the mini-game tier with a frame of its own.
pub(super) fn lights(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let tiles = crate::stage::kit::picture(&mut scene, "sprites2d/cave-tiles.png", true);
    let window = |x: i32, y: i32| (5..9).contains(&x) && (10..13).contains(&y);
    let rock = |x: i32, y: i32| {
        !(3..15).contains(&y)
            || !(2..30).contains(&x)
            || ((15..17).contains(&x) && y < 11)
            || ((22..27).contains(&x) && y == 7)
    };
    // The sky, behind the wall's window: unlit, its night dimmed.
    let mut sky = cave_layer(tiles, -21, false, |x, y| window(x, y).then_some(3));
    sky.color = [0.26, 0.28, 0.4, 1.0];
    scene.sprite.tile_layers.push(sky);
    // The back wall, with the window cut out.
    scene
        .sprite
        .tile_layers
        .push(cave_layer(tiles, -20, true, |x, y| {
            (!window(x, y) && !rock(x, y)).then_some(2)
        }));
    // The rock: mossy where open air is above it.
    scene
        .sprite
        .tile_layers
        .push(cave_layer(tiles, -19, true, |x, y| {
            rock(x, y).then(|| if rock(x, y + 1) || y >= 15 { 0 } else { 1 })
        }));
    // The window's dressed-stone frame and sill (tiles x 5..9, y 10..13:
    // world x -11..-7, y 1..4), lit as the wall is.
    let stone = crate::stage::kit::picture(&mut scene, "sprites2d/vault-block.png", true);
    for (center, size) in [
        (Vec2::new(-9.0, 4.15), Vec2::new(4.6, 0.3)),
        (Vec2::new(-11.15, 2.5), Vec2::new(0.3, 3.6)),
        (Vec2::new(-6.85, 2.5), Vec2::new(0.3, 3.6)),
        (Vec2::new(-9.0, 0.78), Vec2::new(5.0, 0.45)),
        (Vec2::new(-9.0, 2.5), Vec2::new(0.14, 3.0)),
    ] {
        scene.add_sprite(Sprite {
            texture: Some(stone),
            position: center.extend(0.0),
            size,
            color: [0.62, 0.6, 0.58, 1.0],
            layer: -19,
            ..Default::default()
        });
    }
    // The ranger on the floor (hit), the torch on the wall by its light
    // and the crystal on the ledge under its own: lit sprites.
    let ranger = stand_painted(&mut scene, "hero-ranger", Vec2::new(-5.0, -6.0), 1.7, -18);
    scene.sprite.sprite_fx.push(SpriteFx {
        sprite: ranger,
        flash: [1.0, 1.0, 1.0, 0.6],
        ..Default::default()
    });
    stand_painted(&mut scene, "torch", Vec2::new(-10.0, -5.2), 1.5, -18);
    stand_painted(&mut scene, "crystal", Vec2::new(8.5, -1.0), 1.2, -18);
    // The stair against the pillar's right side: three runs of blocks, its
    // stepped outline one concave polygon occluder.
    for (min, max) in [
        (Vec2::new(1.0, -6.0), Vec2::new(2.0, -4.2)),
        (Vec2::new(2.0, -6.0), Vec2::new(3.0, -4.8)),
        (Vec2::new(3.0, -6.0), Vec2::new(4.0, -5.4)),
    ] {
        blocks(
            &mut scene,
            stone,
            min,
            max,
            0.6,
            [0.7, 0.68, 0.66, 1.0],
            -17,
        );
    }
    scene.sprite.occluders_2d.push(Occluder2d::polygon(
        Vec2::new(2.5, -5.1),
        0.0,
        &[
            (-1.5, -0.9),
            (1.5, -0.9),
            (1.5, -0.3),
            (0.5, -0.3),
            (0.5, 0.3),
            (-0.5, 0.3),
            (-0.5, 0.9),
            (-1.5, 0.9),
        ]
        .map(|(x, y)| Vec2::new(x, y)),
    ));
    // Glowing coins on the floor, the last under the lower crate.
    let coin = scene.add_texture(coin_frame(0));
    scene.set_texture_filter(coin, TextureFilter::Nearest);
    for (i, x) in [1.5f32, 4.3, 7.8, 5.4].into_iter().enumerate() {
        let y = if i == 0 { -4.2 } else { -6.0 };
        let index = scene.sprite.sprites.len() as u32;
        scene.add_sprite(Sprite {
            texture: Some(coin),
            position: Vec3::new(x, y, 0.0),
            size: Vec2::splat(0.45),
            anchor: Vec2::new(0.5, 0.0),
            layer: -17,
            ..Default::default()
        });
        scene.sprite.sprite_fx.push(SpriteFx {
            sprite: index,
            glow: 1.5 + i as f32 * 0.2,
            ..Default::default()
        });
    }
    // Two normal-mapped crates side by side, each casting from its sprite.
    let crate_tex = crate_texture(&mut scene);
    let normals = crate_normals(&mut scene);
    scene.set_texture_normal(crate_tex, Some(normals));
    for (center, size, rotation) in [
        (Vec2::new(5.4, -5.4), 1.2, 0.0),
        (Vec2::new(6.8, -5.6), 0.8, 0.0),
    ] {
        let sprite = Sprite {
            texture: Some(crate_tex),
            position: center.extend(0.0),
            size: Vec2::splat(size),
            rotation,
            layer: -16,
            ..Default::default()
        };
        scene
            .sprite
            .occluders_2d
            .push(Occluder2d::from_sprite(&sprite, 0.02));
        scene.add_sprite(sprite);
    }
    // The torch's flames: 2D sprite particles from a flipbook sheet that
    // glow, in the lit range.
    let flame = crate::stage::textures::flame_sheet(&mut scene);
    let flames = scene.add_emitter(ParticleEmitter {
        max_particles: 120,
        shape: EmitterShape::Cone {
            angle_degrees: 10.0,
            radius: 0.08,
        },
        rate: 60.0,
        lifetime: [0.5, 0.8],
        speed: [0.5, 0.8],
        size: [0.35, 0.5],
        size_over_life: Curve::new(&[(0.0, 0.7), (0.3, 1.0), (1.0, 0.3)]),
        color_over_life: ColorCurve::new(&[
            (0.0, [1.0, 1.0, 1.0, 0.0]),
            (0.15, [1.0, 1.0, 1.0, 1.0]),
            (1.0, [1.0, 0.5, 0.2, 0.0]),
        ]),
        color: [1.6, 1.3, 1.0, 1.0],
        gravity: Vec3::new(0.0, 1.0, 0.0),
        noise: ParticleNoise {
            strength: 1.0,
            frequency: 2.0,
            scroll: 1.0,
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
        render: ParticleRender::Sprite { layer: -15 },
        look: Some(FxLook::EMISSIVE),
        ..Default::default()
    });
    scene.effects.particles.push(ParticleSystem::new(
        1,
        flames,
        Mat4::from_translation(Vec3::new(-10.0, -3.8, 0.0)),
        3,
        0,
    ));
    // Magic motes round the crystal: untextured soft dots that glow.
    let motes = scene.add_emitter(ParticleEmitter {
        max_particles: 80,
        shape: EmitterShape::Sphere {
            radius: 0.6,
            surface: false,
        },
        rate: 30.0,
        lifetime: [1.5, 2.5],
        speed: [0.1, 0.3],
        size: [0.08, 0.16],
        size_over_life: Curve::new(&[(0.0, 0.0), (0.3, 1.0), (1.0, 0.0)]),
        color: [0.6, 0.9, 1.6, 1.0],
        gravity: Vec3::new(0.0, 0.2, 0.0),
        render: ParticleRender::Sprite { layer: -15 },
        look: Some(FxLook::EMISSIVE),
        ..Default::default()
    });
    scene.effects.particles.push(ParticleSystem::new(
        2,
        motes,
        Mat4::from_translation(Vec3::new(8.5, -0.2, 0.0)),
        4,
        0,
    ));
    // A dark cave: little light but the lights'. Every layer up to the
    // default top of the lit range (99) is lit; the label's is above it.
    scene.sprite.lighting_2d = Some(Lighting2d {
        ambient: Vec3::splat(0.04),
        ..Default::default()
    });
    scene.sprite.lights_2d = vec![
        // The torch.
        Light2d {
            position: Vec2::new(-10.0, -4.0),
            color: Vec3::new(1.0, 0.62, 0.3),
            intensity: 1.5,
            radius: 11.0,
            falloff: 1.8,
            source_radius: 0.3,
            ..Default::default()
        },
        // The crystal.
        Light2d {
            position: Vec2::new(8.5, 0.6),
            color: Vec3::new(0.4, 0.7, 1.0),
            intensity: 1.3,
            radius: 7.0,
            falloff: 1.6,
            source_radius: 0.15,
            ..Default::default()
        },
        // Daylight through a crack in the ceiling, down onto the crates.
        Light2d {
            position: Vec2::new(1.5, 5.9),
            color: Vec3::new(0.85, 0.9, 1.0),
            intensity: 2.0,
            radius: 18.0,
            falloff: 1.0,
            source_radius: 0.2,
            kind: Light2dKind::Spot,
            direction: Vec2::new(4.5, -11.9).normalize(),
            ..Default::default()
        },
    ];
    // The pillar (tiles x 15..17, y 3..11) and the ledge (x 22..27, y 7),
    // in world units round the origin.
    scene.sprite.occluders_2d.extend([
        Occluder2d {
            center: Vec2::new(0.0, -2.0),
            half_size: Vec2::new(1.0, 4.0),
            ..Default::default()
        },
        Occluder2d {
            center: Vec2::new(8.5, -1.5),
            half_size: Vec2::new(2.5, 0.5),
            ..Default::default()
        },
    ]);
    let font = crate::stage::text::load_font(&mut scene)?;
    scene.sprite.texts.push(Text {
        position: Vec3::new(-12.0, 4.6, 0.0),
        size: 0.6,
        color: [1.0, 0.95, 0.8, 1.0],
        layer: 100,
        ..font.text("Cave 1   coins x3")
    });
    // The glow buffer the coins, flames and motes write: on, at its default.
    scene.look.post.glow = Some(Glow::default());
    // Framed on the lights, the pillar and the ledge, the cave's ceiling
    // just out of view.
    scene.frame.camera = Camera::orthographic_2d(Vec2::new(-0.5, -1.4), 13.5);
    // A 2D project's look (`RenderScene::flat`).
    scene.flat();
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    g.scene = scene;
    g.frames = 60;
    g.update = Some(crate::stage::clock::tick_update);
    // Nearest texels on pixel centres, as 2d-sprites-array: WebGPU on
    // D3D12 against Metal's frame: RMSE 0.0306, 2.78 % outliers.
    g.cross_tolerance = Tolerance {
        channel: 32,
        max_outlier_fraction: 0.042,
        rmse: 0.046,
        ..Tolerance::CROSS_PLATFORM
    };
    Ok(())
}
