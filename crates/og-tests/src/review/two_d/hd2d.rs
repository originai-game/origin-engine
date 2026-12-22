//! `2d-sprites-3d`: sprites standing in a 3D set (HD-2D): billboards,
//! drop shadows on flat ground and on terrain, untonemapped sprites.

use super::set::painted;
use crate::registry::GfxScene;
use crate::stage::textures::texture;
use glam::{Mat4, Vec2, Vec3};
use og_render::{
    Bloom, Camera, ColorSpace, Light2d, Lighting2d, Mips, RenderScene, ShadowGround, Sprite,
    SpriteArray, SpriteFacing, SpriteFx, SpriteShadow, TextureArrayData, TextureData,
    TextureFilter, TextureSource, View, ViewTarget,
};

/// The flags' top in the shrine court, which the cards stand on and the
/// shadows lie on.
const FLAGS: f32 = 0.01;

/// One layer of a rune token's flipbook: a 16 x 16 pixel-art wheel whose
/// spoke points at `frame` eighths of a turn, in that frame's hue.
fn rune_frame(frame: u32) -> TextureData {
    let hues = [
        [255, 80, 70],
        [255, 170, 50],
        [240, 230, 70],
        [110, 220, 90],
        [60, 210, 200],
        [70, 130, 255],
        [160, 90, 255],
        [250, 100, 200],
    ];
    let c = hues[frame as usize % 8];
    let angle = frame as f32 * std::f32::consts::TAU / 8.0;
    let mut t = texture(16, ColorSpace::Srgb, |u, v| {
        let (x, y) = (u - 0.5, 0.5 - v);
        let r = (x * x + y * y).sqrt();
        let along = x * angle.cos() + y * angle.sin();
        let across = -x * angle.sin() + y * angle.cos();
        if (0.36..0.47).contains(&r) {
            [c[0], c[1], c[2], 255]
        } else if along > 0.0 && r < 0.4 && across.abs() < 0.07 {
            [255, 255, 255, 255]
        } else if r < 0.1 {
            [40, 40, 50, 255]
        } else {
            [0, 0, 0, 0]
        }
    });
    t.mips = Mips::None;
    t
}

/// Sprites in a 3D set, the HD-2D party in the shrine court seen from above
/// and to the side, every sprite path of `RenderScene::sprite_facing` and
/// `SpriteShadow` on flat ground:
/// - left: a knight flat in the xy plane (`SpriteFacing::None`, sheared by
///   the camera's angle, no shadow); front, a second knight also flat whose
///   drop shadow (darker, 0.8) runs from its feet along the sun;
/// - upright (`CameraY`) oaks and the mage casting sun-facing drop shadows;
/// - a rune token drawn from a texture array (nearest), flat, with a drop
///   shadow (a texture array sprite's shadow);
/// - a heraldic shield sign facing the camera, turned in its plane;
/// - two translucent spirit puffs facing the camera, sorted back to front
///   though submitted near first (the far red one under the near blue);
/// - one oak behind the camera, culled (`FrameStats::sprites_culled`);
/// - far left, the ranger 2D-lit (layer 1, `Lighting2d`) by a lantern's
///   warm glow, darkened to the ambient away from it;
/// - top right, a picture-in-picture view from the side (`ViewTarget::
///   Viewport`) that every billboard turns to as well, the flat knights
///   seen nearly edge on.
///
/// A crate and a stone lantern cast the sun's own shadows beside them.
pub(super) fn sprites_3d(g: &mut GfxScene) -> Result<(), String> {
    use crate::stage::kit;
    let mut scene = RenderScene::new();
    crate::stage::court::court(&mut scene);
    kit::prop(&mut scene, "crate").place(&mut scene, Vec3::new(-1.6, 0.0, 2.2), 0.5, 0.9);
    kit::prop(&mut scene, "toro").place(&mut scene, Vec3::new(-6.3, 0.0, -0.6), 0.3, 1.6);
    let (oak, oak_aspect) = painted(&mut scene, "tree-oak");
    let (sign, sign_aspect) = painted(&mut scene, "sign-shield");
    // A soft puff (white; the sprite's colour tints it).
    let puff = scene.add_texture(texture(64, ColorSpace::Srgb, |u, v| {
        let d = (Vec2::new(u - 0.5, v - 0.5).length() * 2.0).min(1.0);
        [255, 255, 255, ((1.0 - d * d) * 255.0) as u8]
    }));
    let (knight, knight_aspect) = painted(&mut scene, "hero-knight");
    let (mage, mage_aspect) = painted(&mut scene, "hero-mage");
    let (ranger, ranger_aspect) = painted(&mut scene, "hero-ranger");
    let runes = scene
        .add_texture_array(TextureArrayData {
            layers: (0..8).map(|k| TextureSource::Rgba(rune_frame(k))).collect(),
        })
        .expect("eight frames of one size");
    scene.set_texture_array_filter(runes, TextureFilter::Nearest);
    let stand = |texture: Option<_>, x: f32, z: f32, size: Vec2| Sprite {
        texture,
        position: Vec3::new(x, FLAGS, z),
        size,
        anchor: Vec2::new(0.5, 0.0),
        ..Default::default()
    };
    let add = |scene: &mut RenderScene, sprite: Sprite, facing: SpriteFacing, shadow: f32| {
        let i = scene.sprite.sprites.len();
        scene.add_sprite(sprite);
        scene.sprite.sprite_facing.resize(i, SpriteFacing::None);
        scene.sprite.sprite_facing.push(facing);
        if shadow > 0.0 {
            scene.sprite.sprite_shadows.push(SpriteShadow {
                sprite: i as u32,
                opacity: shadow,
                ground: ShadowGround {
                    height: FLAGS,
                    ..Default::default()
                },
            });
        }
        i as u32
    };
    let hero = |aspect: f32| Vec2::new(1.7 * aspect, 1.7);
    // In the xy plane: sheared by the camera's angle; one without a
    // shadow, one casting a dark one.
    add(
        &mut scene,
        stand(Some(knight), -3.4, -0.4, hero(knight_aspect)),
        SpriteFacing::None,
        0.0,
    );
    add(
        &mut scene,
        stand(Some(knight), 0.6, 3.6, hero(knight_aspect)),
        SpriteFacing::None,
        0.8,
    );
    // A rune token from the texture array, flat, with its shadow.
    let rune = add(
        &mut scene,
        stand(None, 1.4, 2.0, Vec2::splat(1.0)),
        SpriteFacing::None,
        0.6,
    );
    scene.sprite.sprite_arrays.push(SpriteArray {
        sprite: rune,
        array: runes,
        layer: 3,
    });
    // Upright, turned about y: two oaks and the mage, with drop shadows
    // cast by their sun-facing cards.
    let oak_size = Vec2::new(3.0 * oak_aspect, 3.0);
    add(
        &mut scene,
        stand(Some(oak), -1.2, -1.6, oak_size),
        SpriteFacing::CameraY,
        0.6,
    );
    add(
        &mut scene,
        stand(Some(oak), 3.6, -3.0, oak_size),
        SpriteFacing::CameraY,
        0.6,
    );
    add(
        &mut scene,
        stand(Some(mage), 0.6, 0.4, hero(mage_aspect)),
        SpriteFacing::CameraY,
        0.5,
    );
    // In the view plane, turned 0.35 rad within it: the sign floats.
    add(
        &mut scene,
        Sprite {
            texture: Some(sign),
            position: Vec3::new(2.6, 1.9, -0.6),
            size: Vec2::new(1.1 * sign_aspect, 1.1),
            rotation: 0.35,
            ..Default::default()
        },
        SpriteFacing::Camera,
        0.0,
    );
    // Two translucent spirit puffs facing the camera, submitted near
    // first: the far red one must draw first, the near blue one over it.
    add(
        &mut scene,
        Sprite {
            texture: Some(puff),
            position: Vec3::new(3.7, 3.4, 3.1),
            size: Vec2::splat(1.2),
            color: [0.3, 0.55, 1.0, 0.6],
            ..Default::default()
        },
        SpriteFacing::Camera,
        0.0,
    );
    add(
        &mut scene,
        Sprite {
            texture: Some(puff),
            position: Vec3::new(2.4, 2.6, 1.2),
            size: Vec2::splat(1.7),
            color: [1.0, 0.35, 0.25, 0.6],
            ..Default::default()
        },
        SpriteFacing::Camera,
        0.0,
    );
    // Behind the camera: culled by its bounds.
    add(
        &mut scene,
        stand(Some(oak), 0.0, 30.0, oak_size),
        SpriteFacing::CameraY,
        0.0,
    );
    // 2D-lit (layer 1 is the lit range): the ranger by the lantern's warm
    // glow, darkened to the ambient away from it.
    add(
        &mut scene,
        Sprite {
            layer: 1,
            ..stand(Some(ranger), -5.0, 0.0, hero(ranger_aspect))
        },
        SpriteFacing::CameraY,
        0.0,
    );
    scene.sprite.lighting_2d = Some(Lighting2d {
        ambient: Vec3::splat(0.25),
        min_layer: 1,
        max_layer: 1,
        resolution: 1.0,
        ..Default::default()
    });
    scene.sprite.lights_2d.push(Light2d {
        position: Vec2::new(-5.7, 0.1),
        color: Vec3::new(1.0, 0.7, 0.3),
        intensity: 2.0,
        radius: 1.1,
        cast_shadows: false,
        ..Default::default()
    });
    // Afternoon: the sun 40° up, over the camera's right shoulder.
    crate::stage::light::physical_light_under(&mut scene, Vec3::new(0.7, 0.75, 0.35));
    scene.lighting.light.cast_shadows = true;
    scene.frame.camera = Camera {
        position: Vec3::new(6.2, 3.9, 6.0),
        target: Vec3::new(-0.4, 1.0, -0.9),
        far: 2500.0,
        ..Default::default()
    };
    // From the side: every billboard turns to this camera too.
    scene.frame.views.push(View {
        camera: Camera {
            position: Vec3::new(-10.0, 2.2, -0.8),
            target: Vec3::new(0.0, 1.0, -0.8),
            far: 2500.0,
            ..Default::default()
        },
        target: ViewTarget::Viewport([0.68, 0.03, 0.29, 0.29]),
        ..Default::default()
    });
    g.scene = scene;
    Ok(())
}

/// `@terrain`'s hills: heights in metres at world x, z, with a hollow
/// 0.4 m deep and about 1.4 m across under the middle of the shadow of the
/// figure at (-0.9, 0.9), which bends into it.
fn shadow_hills(x: f32, z: f32) -> f32 {
    let pit = Vec2::new(x + 1.25, z - 1.45).length_squared();
    0.55 * (0.45 * x + 0.3).sin() * (0.38 * z).cos() + 0.25 * (0.9 * z + 1.1).sin() + 0.6
        - 0.4 * (-pit / (0.6 * 0.6)).exp()
}

/// `@terrain`: drop shadows off the plane y = 0, the only frame of a
/// `ShadowGround` that is not flat. Figures on grassy terrain hills, each
/// shadow on the plane `ShadowGround::fit` fits to the slope under its
/// feet (as og-runtime fits it): front, one down a slope facing away from
/// the sun and one up a slope facing it; left, one in a hollow; middle,
/// one whose shadow bends into a hollow narrower than itself
/// (`ShadowBend`); right, one on a plank deck 1.9 m up, its shadow at the
/// deck's height (`ShadowGround::level`); and left of middle one beside a
/// rubble wall whose cascaded shadow its drop shadow fades into.
pub(super) fn terrain(g: &mut GfxScene) -> Result<(), String> {
    use og_render::{Terrain, TerrainData, TerrainLayer};
    let mut scene = RenderScene::new();
    // 48 m of grassy hills sampled every half metre (the clipmap's finest
    // level), the kit's hills beyond them.
    let (columns, rows, size) = (97u32, 97u32, Vec2::splat(48.0));
    let cell = size / Vec2::new(columns as f32 - 1.0, rows as f32 - 1.0);
    let heights: Vec<f32> = (0..rows)
        .flat_map(|r| {
            (0..columns).map(move |c| {
                let p = -size * 0.5 + Vec2::new(c as f32, r as f32) * cell;
                shadow_hills(p.x, p.y)
            })
        })
        .collect();
    let data = TerrainData {
        size,
        columns,
        rows,
        heights: heights.into(),
        control: None,
        holes: None,
        halo: None,
        start: [0, 0],
    };
    let (grass, grass_normal) = crate::stage::kit::layer_maps(&mut scene, "grass");
    let handle = scene.add_terrain(data.clone());
    scene.world.terrains.push(Terrain {
        layers: vec![TerrainLayer {
            albedo: Some(grass),
            normal: Some(grass_normal),
            color: Vec3::new(0.72, 1.05, 0.5),
            tile: 3.5,
            anti_tiling: 0.5,
            ..Default::default()
        }],
        ..Terrain::new(handle)
    });
    crate::stage::kit::hills(&mut scene, None);
    // A plank watch platform whose top is 1.9 m up, and a rubble wall
    // casting the sun's shadow.
    let deck_top = 1.9;
    let planks = crate::stage::kit::surface_tinted(&mut scene, "planks", [0.62, 0.5, 0.4]);
    let deck = scene.add_mesh(crate::stage::kit::block(
        Vec3::new(1.5, -0.6, -0.7),
        Vec3::new(3.9, deck_top, 1.1),
        1.2,
    ));
    scene.add_instance(deck, planks, Mat4::IDENTITY);
    let rubble = crate::stage::kit::surface_tinted(&mut scene, "stone", [0.75, 0.7, 0.62]);
    let wall = scene.add_mesh(crate::stage::kit::block(
        Vec3::new(-3.5, -0.4, -2.4),
        Vec3::new(-0.9, 3.6, -2.0),
        1.5,
    ));
    scene.add_instance(wall, rubble, Mat4::IDENTITY);
    let figures = [
        painted(&mut scene, "hero-knight"),
        painted(&mut scene, "hero-mage"),
        painted(&mut scene, "hero-ranger"),
    ];
    let sun = Vec3::new(0.35, 0.75, -0.6);
    let stand = |scene: &mut RenderScene, x: f32, z: f32, figure: usize, deck: bool| {
        let height = if deck {
            deck_top
        } else {
            data.height(Vec2::new(x, z))
        };
        let (texture, aspect) = figures[figure % figures.len()];
        let sprite = Sprite {
            texture: Some(texture),
            position: Vec3::new(x, height, z),
            size: Vec2::new(1.6 * aspect, 1.6),
            anchor: Vec2::new(0.5, 0.0),
            ..Default::default()
        };
        let ground = if deck {
            ShadowGround::level(deck_top)
        } else {
            ShadowGround::fit(|x, z| data.height(Vec2::new(x, z)), &sprite, sun)
        };
        let i = scene.sprite.sprites.len() as u32;
        scene.add_sprite(sprite);
        scene.sprite.sprite_shadows.push(SpriteShadow {
            sprite: i,
            opacity: 0.6,
            ground,
        });
    };
    stand(&mut scene, 0.6, 2.2, 0, false);
    stand(&mut scene, 0.4, -1.2, 1, false);
    stand(&mut scene, -3.6, 2.4, 2, false);
    stand(&mut scene, -0.9, 0.9, 1, false);
    stand(&mut scene, 3.5, -0.4, 2, true);
    stand(&mut scene, -2.8, 0.1, 0, false);
    // Afternoon: the sun 49° up behind the hills to the right.
    crate::stage::light::physical_light_under(&mut scene, sun);
    scene.lighting.light.cast_shadows = true;
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 5.6, 8.5),
        target: Vec3::new(0.0, 0.8, -0.2),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

/// A 16² pixel speech bubble: a cream body with a dark rim, a tail at
/// the bottom left, a red "!" (sRGB, no mips; drawn nearest).
fn bubble_texture() -> TextureData {
    let mut t = texture(16, ColorSpace::Srgb, |u, v| {
        let (x, y) = ((u * 16.0) as i32, (v * 16.0) as i32);
        let cream = [242, 228, 196, 255];
        let rim = [52, 38, 58, 255];
        let red = [200, 40, 40, 255];
        match (x, y) {
            (7..=8, 3..=7) | (7..=8, 9..=10) => red,
            (2..=13, 2..=11) => cream,
            (1 | 14, 2..=11) | (2..=13, 1 | 12) => rim,
            (3..=4, 13) | (3, 14) => rim,
            _ => [0, 0, 0, 0],
        }
    });
    t.mips = Mips::None;
    t
}

/// `@untonemapped`: `SpriteFx::tone_mapped` false, the only frame of
/// sprites drawn after the tone curve. An HD-2D village square on a
/// bright evening (AgX, TAA settled over 16 frames: the history carries
/// the sprites' alpha), quest givers with cream pixel "!" bubbles over
/// their heads:
/// - over the knight, left: tone mapped, from a texture array a layer
///   below the rest, blown towards white and blooming (its array group is
///   bound when it draws before the first untonemapped run);
/// - over the mage: untonemapped, its cream and red as authored and no
///   bloom round it, a tone-mapped blue marker drawn over its corner (a
///   higher layer) still on the curve;
/// - over the ranger, right: untonemapped and half behind a column (still
///   depth tested);
/// - over the loot crate: untonemapped from a texture array.
pub(super) fn untonemapped(g: &mut GfxScene) -> Result<(), String> {
    use crate::stage::kit;
    let mut scene = RenderScene::new();
    crate::stage::court::court(&mut scene);
    kit::prop(&mut scene, "townhouse").place(&mut scene, Vec3::new(-1.5, 0.0, -8.0), 0.0, 7.5);
    kit::prop(&mut scene, "column").place(&mut scene, Vec3::new(2.2, 0.0, -0.2), 0.0, 3.0);
    kit::prop(&mut scene, "crate").place(&mut scene, Vec3::new(0.7, 0.0, -1.6), 0.3, 0.9);
    kit::prop(&mut scene, "barrel").place(&mut scene, Vec3::new(-3.6, 0.0, -1.2), 0.0, 1.0);
    kit::prop(&mut scene, "streetlamp").place(&mut scene, Vec3::new(4.4, 0.0, -2.8), 0.0, 3.6);
    for (name, x, z) in [
        ("hero-knight", -2.2, -0.2),
        ("hero-mage", -0.6, 0.0),
        ("hero-ranger", 2.85, -0.6),
    ] {
        let (texture, aspect) = painted(&mut scene, name);
        scene.add_sprite(Sprite {
            texture: Some(texture),
            position: Vec3::new(x, FLAGS, z),
            size: Vec2::new(1.7 * aspect, 1.7),
            anchor: Vec2::new(0.5, 0.0),
            layer: -2,
            ..Default::default()
        });
    }
    let bubble = scene.add_texture(bubble_texture());
    scene.set_texture_filter(bubble, TextureFilter::Nearest);
    let bubbles = scene
        .add_texture_array(TextureArrayData {
            layers: vec![TextureSource::Rgba(bubble_texture())],
        })
        .expect("one layer");
    scene.set_texture_array_filter(bubbles, TextureFilter::Nearest);
    let at = |x: f32, y: f32, z: f32| Sprite {
        texture: Some(bubble),
        position: Vec3::new(x, y, z),
        size: Vec2::splat(0.8),
        ..Default::default()
    };
    let add = |scene: &mut RenderScene, sprite: Sprite, tone_mapped: bool| {
        let i = scene.sprite.sprites.len() as u32;
        scene.add_sprite(sprite);
        if !tone_mapped {
            scene.sprite.sprite_fx.push(SpriteFx {
                sprite: i,
                tone_mapped,
                ..Default::default()
            });
        }
        i
    };
    let left = add(
        &mut scene,
        Sprite {
            texture: None,
            layer: -1,
            ..at(-2.05, 2.25, -0.2)
        },
        true,
    );
    scene.sprite.sprite_arrays.push(SpriteArray {
        sprite: left,
        array: bubbles,
        layer: 0,
    });
    add(&mut scene, at(-0.45, 2.25, 0.0), false);
    add(&mut scene, at(2.85, 2.25, -0.6), false);
    let loot = add(
        &mut scene,
        Sprite {
            texture: None,
            ..at(0.7, 1.4, -1.6)
        },
        false,
    );
    scene.sprite.sprite_arrays.push(SpriteArray {
        sprite: loot,
        array: bubbles,
        layer: 0,
    });
    add(
        &mut scene,
        Sprite {
            position: Vec3::new(-0.12, 2.58, 0.05),
            size: Vec2::splat(0.24),
            color: [0.2, 0.45, 1.6, 1.0],
            layer: 1,
            ..Default::default()
        },
        true,
    );
    // Evening: the sun 20° up behind the camera's left shoulder.
    crate::stage::light::physical_light_under(&mut scene, Vec3::new(-0.7, 0.35, 0.6));
    scene.lighting.light.cast_shadows = true;
    // Bloom strong enough that the tone-mapped bubble visibly blooms and
    // the untonemapped ones visibly do not: the contrast this frame shows.
    scene.look.post.bloom = Some(Bloom {
        intensity: 0.8,
        ..Default::default()
    });
    scene.frame.camera = Camera {
        position: Vec3::new(0.1, 1.9, 4.7),
        target: Vec3::new(0.2, 1.45, -0.6),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    g.frames = 16;
    Ok(())
}
