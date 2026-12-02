//! `sprites-20k` and `2d-sprites-array`: the sprite batch at scale, and
//! sprites drawn from texture arrays through every sprite path.

use super::set::{backdrop, blocks, painted, stand_painted};
use crate::harness::compare::Tolerance;
use crate::registry::GfxScene;
use crate::stage::textures::texture;
use glam::{Mat4, Vec2, Vec3};
use og_render::{
    Background, Burst, Camera, ColorSpace, EmitterShape, Glow, Mips, Overlay, ParticleBlend,
    ParticleEmitter, ParticleRender, ParticleSystem, RenderScene, SheetMode, Sprite, SpriteArray,
    SpriteBlend, SpriteFx, SpriteSheet, TextureArrayData, TextureArrayHandle, TextureData,
    TextureFilter, TextureSource,
};

/// Where sprite `i` of `n` sits at `frame`: a slowly turning sunflower spiral.
fn sprite_at(i: usize, n: usize, frame: u32) -> (Vec2, f32) {
    let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    let r = (i as f32 / n as f32).sqrt() * 9.5;
    let a = i as f32 * golden + frame as f32 * 0.01;
    (Vec2::new(r * a.cos() * 1.7, r * a.sin()), a)
}

/// The sprite batch at scale, every sprite moved and resubmitted each
/// frame ([`move_sprites`]): 20,000 sprites on a turning sunflower spiral
/// over a near-black background, from three textures (a soft disc on
/// layer 0, a ring and the four shapes of a 2x2 atlas picked by `uv_rect`
/// on layer 1), each tinted by its place on the spiral. The captured frame
/// is the spiral at its last settling frame. Timed by the perf suite (its
/// 4 tiers' baselines) and `og-gfx --costs`.
pub(super) fn field(g: &mut GfxScene) -> Result<(), String> {
    const N: usize = 20_000;
    let mut scene = RenderScene::new();
    let [disc, atlas, ring] = crate::stage::sprites::sprite_textures(&mut scene);
    for i in 0..N {
        let (p, a) = sprite_at(i, N, 0);
        let (texture, uv_rect, layer, size) = match i % 5 {
            0 | 1 => (disc, [0.0, 0.0, 1.0, 1.0], 0, 0.22),
            2 => (ring, [0.0, 0.0, 1.0, 1.0], 1, 0.3),
            _ => {
                let q = (i / 5) % 4;
                let (qu, qv) = ((q % 2) as f32 * 0.5, (q / 2) as f32 * 0.5);
                (atlas, [qu, qv, qu + 0.5, qv + 0.5], 1, 0.26)
            }
        };
        let hue = i as f32 / N as f32;
        scene.add_sprite(Sprite {
            texture: Some(texture),
            position: p.extend(0.0),
            size: Vec2::splat(size),
            rotation: a,
            color: [
                0.4 + 0.6 * (hue * std::f32::consts::TAU).cos().abs(),
                0.4 + 0.6 * (hue * 9.0).sin().abs(),
                0.9,
                0.9,
            ],
            uv_rect,
            layer,
            ..Default::default()
        });
    }
    scene.frame.camera = Camera::orthographic_2d(Vec2::ZERO, 20.0);
    // A 2D project's look (`RenderScene::flat`).
    scene.flat();
    scene.lighting.environment.background = Background::Color(Vec3::new(0.02, 0.02, 0.03));
    g.scene = scene;
    g.update = Some(move_sprites);
    Ok(())
}

/// Moves every sprite along the spiral to where `frame` puts it.
fn move_sprites(scene: &mut RenderScene, frame: u32) {
    let n = scene.sprite.sprites.len();
    for (i, s) in scene.sprite.sprites.iter_mut().enumerate() {
        let (p, a) = sprite_at(i, n, frame);
        s.position = p.extend(0.0);
        s.rotation = a;
    }
}

/// Layer `k` of the vault's smooth array: a wisp's soft glow, orange,
/// green or blue, fading out from a white-hot core.
fn glow_layer(k: usize) -> TextureSource {
    TextureSource::Rgba(texture(64, ColorSpace::Srgb, |u, v| {
        let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() * 2.0;
        let a = ((1.0 - d) * 1.5).clamp(0.0, 1.0).powf(1.3);
        let core = ((0.3 - d) / 0.3).clamp(0.0, 1.0) * 0.85;
        let rgb = [[255, 120, 60], [80, 255, 140], [90, 140, 255]][k]
            .map(|c: u8| (c as f32 + (255.0 - c as f32) * core) as u8);
        [rgb[0], rgb[1], rgb[2], (a * 255.0) as u8]
    }))
}

/// One layer of the vault's coin flipbook: a 32 x 32 pixel-art gold coin
/// `frame` eighths of a turn about its upright axis (0 face on, 2 and 6
/// edge on, 4 its back). The face carries a crescent opening to the right
/// and a shine on its upper left, so a coin drawn flipped reads mirrored.
pub(super) fn coin_frame(frame: u32) -> TextureData {
    let turn = frame as f32 * std::f32::consts::TAU / 8.0;
    let (squash, front) = (turn.cos().abs().max(0.14), turn.cos() > 0.01);
    let mut t = texture(32, ColorSpace::Srgb, |u, v| {
        // The coin's face coordinates: unit circle, y up.
        let (x, y) = ((u - 0.5) / (0.44 * squash), (0.5 - v) / 0.44);
        let r = (x * x + y * y).sqrt();
        if r > 1.0 {
            return [0, 0, 0, 0];
        }
        if squash < 0.2 {
            // Edge on: the milled rim, lit from the left.
            return if x < -0.2 {
                [255, 236, 150, 255]
            } else if ((y * 9.0).floor() as i32).rem_euclid(2) == 0 {
                [196, 132, 30, 255]
            } else {
                [168, 104, 22, 255]
            };
        }
        let rim = r > 0.8;
        let shine = x < -0.25 && y > 0.25 && (0.55..0.8).contains(&r);
        let emblem = if front {
            let inner = ((x + 0.12).powi(2) + y.powi(2)).sqrt() < 0.5;
            let bite = ((x - 0.1).powi(2) + (y - 0.08).powi(2)).sqrt() < 0.42;
            inner && !bite
        } else {
            x.abs() + y.abs() < 0.38
        };
        let face = if front {
            [250, 200, 64]
        } else {
            [222, 162, 44]
        };
        let c = if rim {
            if x < 0.0 && y > 0.0 {
                [255, 226, 120]
            } else {
                [176, 112, 22]
            }
        } else if shine {
            [255, 246, 196]
        } else if emblem {
            [170, 104, 20]
        } else {
            face
        };
        [c[0], c[1], c[2], 255]
    });
    t.mips = Mips::None;
    t
}

/// The vault's coin flipbook as a nearest-filtered texture array.
fn coin_flipbook(scene: &mut RenderScene) -> TextureArrayHandle {
    let coins = scene
        .add_texture_array(TextureArrayData {
            layers: (0..8).map(|k| TextureSource::Rgba(coin_frame(k))).collect(),
        })
        .expect("eight frames of one size");
    scene.set_texture_array_filter(coins, TextureFilter::Nearest);
    coins
}

/// The sprites drawn as layers of texture arrays (`SpriteArray`), through
/// every sprite path, in a dwarven treasure vault of a 2D platformer:
/// - top: two rows of the pixel-art coin flipbook (nearest, no mips), every
///   frame in order, the lower row flipped left to right (`uv_rect`) and
///   tipped, its crescents opening the other way, and glowing (the glow
///   pass, each brighter left to right); one draw a row, one glow draw;
/// - middle: three wisps of the smooth array (linear, mipmapped) added
///   (`SpriteBlend::Additive`) over a stone dais, its three layers in turn;
/// - bottom left: a cauldron's brew throws round, glowing, added sparks,
///   a layer of the smooth array picked at random per spark (2D particles
///   from an array, `SheetMode::Random`);
/// - bottom right: an open chest bursts coins, each stepping through the
///   flipbook's eight layers over its life (`SheetMode::OverLife`);
/// - the HUD, top left: four overlay coins of the flipbook's layers 0, 2,
///   4 and 6 (one draw) beside a plain chest icon.
///
/// Its frame is the particles 60 ticks on; the coins spin only in the
/// frames after it ([`tick_vault`], `og-gfx --sequence`).
pub(super) fn array(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let center = Vec2::new(0.0, -1.0);
    backdrop(
        &mut scene,
        "sprites2d/vault.jpg",
        center,
        12.0,
        [0.55, 0.57, 0.68, 1.0],
    );
    let flipbook = coin_flipbook(&mut scene);
    let glows = scene
        .add_texture_array(TextureArrayData {
            layers: (0..3).map(glow_layer).collect(),
        })
        .expect("three layers of one size");
    let push = |scene: &mut RenderScene, sprite: Sprite, array: TextureArrayHandle, layer: u32| {
        let i = scene.sprite.sprites.len() as u32;
        scene.add_sprite(sprite);
        scene.sprite.sprite_arrays.push(SpriteArray {
            sprite: i,
            array,
            layer,
        });
        i
    };
    // The two rows of the flipbook come first: [`tick_vault`] spins them.
    for row in 0..2 {
        for k in 0..8u32 {
            let uv_rect = if row == 0 {
                [0.0, 0.0, 1.0, 1.0]
            } else {
                [1.0, 0.0, 0.0, 1.0]
            };
            let i = push(
                &mut scene,
                Sprite {
                    position: Vec3::new(-7.0 + k as f32 * 2.0, 3.0 - row as f32 * 2.4, 0.0),
                    size: Vec2::splat(1.6),
                    rotation: row as f32 * 0.3,
                    uv_rect,
                    layer: 1,
                    ..Default::default()
                },
                flipbook,
                k,
            );
            if row == 1 && k % 2 == 1 {
                scene.sprite.sprite_fx.push(SpriteFx {
                    sprite: i,
                    glow: 0.25 + k as f32 * 0.1,
                    ..Default::default()
                });
            }
        }
    }
    // The dais under the wisps: a plain run on layer 0.
    let stone = crate::stage::kit::picture(&mut scene, "sprites2d/vault-block.png", true);
    blocks(
        &mut scene,
        stone,
        Vec2::new(-3.6, -4.4),
        Vec2::new(3.6, -3.2),
        1.2,
        [0.86, 0.86, 0.9, 1.0],
        0,
    );
    // The smooth array added over the dais, its three layers in turn.
    for k in 0..3u32 {
        let i = push(
            &mut scene,
            Sprite {
                position: Vec3::new(-2.4 + k as f32 * 2.4, -2.6, 0.0),
                size: Vec2::splat(2.4),
                color: [1.0, 1.0, 1.0, 0.9],
                layer: 2,
                ..Default::default()
            },
            glows,
            k,
        );
        scene.sprite.sprite_fx.push(SpriteFx {
            sprite: i,
            blend: SpriteBlend::Additive,
            ..Default::default()
        });
    }
    // The cauldron and the chest the emitters stand in, drawn over their
    // particles so the sparks and coins rise out of them.
    stand_painted(&mut scene, "cauldron", Vec2::new(-6.8, -6.9), 2.5, 3);
    stand_painted(&mut scene, "chest", Vec2::new(6.8, -6.9), 2.3, 3);
    // Round, glowing, added sparks from the smooth array, a random layer each.
    let motes = scene.add_emitter(ParticleEmitter {
        max_particles: 96,
        shape: EmitterShape::Cone {
            angle_degrees: 40.0,
            radius: 0.3,
        },
        rate: 30.0,
        bursts: vec![Burst::once(0.0, 12)],
        lifetime: [1.4, 2.0],
        speed: [3.0, 4.5],
        size: [0.5, 0.9],
        gravity: Vec3::new(0.0, -3.0, 0.0),
        array: Some(glows),
        round: true,
        sheet: SpriteSheet {
            mode: SheetMode::Random,
            ..Default::default()
        },
        blend: Some(ParticleBlend::Additive),
        render: ParticleRender::Sprite { layer: 2 },
        glow: 0.6,
        ..Default::default()
    });
    scene.effects.particles.push(ParticleSystem::new(
        1,
        motes,
        Mat4::from_translation(Vec3::new(-6.8, -4.7, 0.0)),
        5,
        0,
    ));
    // The flipbook's eight layers over each coin's life, alpha blended.
    let wheels = scene.add_emitter(ParticleEmitter {
        max_particles: 64,
        shape: EmitterShape::Cone {
            angle_degrees: 45.0,
            radius: 0.2,
        },
        rate: 6.0,
        bursts: vec![Burst::once(0.0, 6)],
        lifetime: [2.0, 2.0],
        speed: [3.0, 4.0],
        size: [0.8, 0.8],
        gravity: Vec3::new(0.0, -2.5, 0.0),
        array: Some(flipbook),
        sheet: SpriteSheet {
            mode: SheetMode::OverLife { cycles: 1.0 },
            ..Default::default()
        },
        blend: Some(ParticleBlend::Alpha),
        render: ParticleRender::Sprite { layer: 2 },
        ..Default::default()
    });
    scene.effects.particles.push(ParticleSystem::new(
        2,
        wheels,
        Mat4::from_translation(Vec3::new(6.8, -5.4, 0.0)),
        6,
        0,
    ));
    // The HUD: four flipbook coins (one draw) and a plain chest icon.
    let (chest, aspect) = painted(&mut scene, "chest");
    let mut overlay = Overlay::new(1280.0, 720.0, 0.0);
    for (n, k) in [0u32, 2, 4, 6].into_iter().enumerate() {
        let i = overlay.sprites.len() as u32;
        overlay.sprites.push(Sprite {
            position: Vec3::new(24.0 + n as f32 * 56.0, 24.0, 0.0),
            size: Vec2::splat(48.0),
            anchor: Vec2::ZERO,
            ..Default::default()
        });
        overlay.sprite_arrays.push(SpriteArray {
            sprite: i,
            array: flipbook,
            layer: k,
        });
    }
    overlay.sprites.push(Sprite {
        texture: Some(chest),
        position: Vec3::new(24.0 + 4.0 * 56.0 + 8.0, 20.0, 0.0),
        size: Vec2::new(56.0 * aspect, 56.0),
        anchor: Vec2::ZERO,
        ..Default::default()
    });
    scene.ui.overlay = Some(overlay);
    // The glow buffer the coins and sparks write: on, at its default.
    scene.look.post.glow = Some(Glow::default());
    scene.frame.camera = Camera::orthographic_2d(center, 12.0);
    // A 2D project's look (`RenderScene::flat`).
    scene.flat();
    scene.lighting.environment.background = Background::Color(Vec3::new(0.02, 0.02, 0.03));
    g.scene = scene;
    g.frames = VAULT_FRAMES;
    g.update = Some(tick_vault);
    // Nearest texels whose edges fall on pixel centres: each backend
    // breaks the tie its own way; WebGPU on D3D12 against Metal's frame:
    // RMSE 0.0205, 0.136 % outliers.
    g.cross_tolerance = Tolerance {
        rmse: 0.031,
        ..Tolerance::CROSS_PLATFORM
    };
    Ok(())
}

/// The vault's settling frames: its particles 60 ticks (a second) on.
const VAULT_FRAMES: u32 = 60;

/// Ticks each frame of the coin flipbook holds when it spins (12 a second).
const COIN_TICKS: u32 = 5;

/// The vault at `frame`: every clock at that tick; past its settling
/// frames (`og-gfx --sequence`) the rows' sixteen coins spin through the
/// flipbook from the frame each shows, a turn in eight frames of 5 ticks.
fn tick_vault(scene: &mut RenderScene, frame: u32) {
    crate::stage::clock::tick_all(scene, frame as u64);
    let Some(after) = frame.checked_sub(VAULT_FRAMES) else {
        return;
    };
    // The settled frame's coins hold for a frame's ticks, then turn.
    let turn = (after + 1) / COIN_TICKS;
    for (j, a) in scene.sprite.sprite_arrays.iter_mut().take(16).enumerate() {
        a.layer = (j as u32 + turn) % 8;
    }
}
