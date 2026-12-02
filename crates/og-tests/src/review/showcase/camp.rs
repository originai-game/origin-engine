//! Everything at once: a camp of glTF figures and dropships at dusk with
//! its effects, and a game's HUD over it.

use crate::fx_scenes::{
    DECAL_RUNE, DECAL_SCORCH, beam_texture, campfire, decal_sheet, light_campfire, logs, terrain,
    tick_all,
};
use crate::registry::GfxScene;
use glam::{Mat4, Quat, Vec2, Vec3};
use og_render::{
    Background, Beam, Camera, ColorCurve, Curve, Decal, DirectionalLight, Environment, LightDesc,
    LightKind, Material, ProceduralSky, RenderScene, RibbonUv, Sprite, Text, Trail, TrailStyle,
    shapes,
};

/// The tick the camp starts at (its particles and trails under way).
const START_TICK: u64 = 150;

/// `showcase`: everything a game draws at once, after 16 frames of the
/// default TAA, bloom, metered exposure and AgX.
///
/// - Three trickster figures (skinned glTF) and two dropships on rolling
///   ground, a warm low sun on the left casting their cascaded shadows
///   under the plain sky (no look).
/// - A spot from above (shadowed), a blue point light by the right ship
///   (shadowed) and a red one low on the left; three emissive orbs that
///   bloom.
/// - A campfire between the figures (GPU particles: flames, smoke, embers
///   bouncing on the depth) with its light; scorch decals under the ships
///   and the fire, a glowing rune decal; an energy beam tethering the
///   ships; two wisps circling with trails.
/// - A world-space title ("Origin Engine 原点引擎", MSDF text) glowing over
///   the scene and a swirl of sprites.
/// - The grading stack: the teal-orange LUT, vignette, chromatic
///   aberration and grain.
pub(super) fn showcase(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = models()?;
    effects(&mut scene);
    g.scene = scene;
    g.frames = 16;
    g.update = Some(update);
    Ok(())
}

/// `showcase@hud`: the showcase under a game's HUD in the screen-space
/// overlay ([`hud`]), drawn after the 3D frame's post-processing, so none
/// of it (tone curve, bloom, grading, TAA) touches the HUD's colours or
/// edges.
pub(super) fn with_hud(g: &mut GfxScene) -> Result<(), String> {
    hud(&mut g.scene)
}

/// The figures, the ships, the lights, the title and the sprites.
fn models() -> Result<RenderScene, String> {
    let mut scene = RenderScene::new();
    let models = [
        crate::scenes::load("trickster.glb")?,
        crate::scenes::load("dropship.glb")?,
    ];
    let parts: Vec<_> = models.iter().map(|m| (m.add_to(&mut scene), m)).collect();
    terrain(&mut scene, 60.0);
    let place = |scene: &mut RenderScene, k: usize, pos: Vec3, yaw: f32, height: f32| {
        let (p, m) = &parts[k];
        let scale = height / (m.max - m.min).max_element().max(1e-3);
        let t = Mat4::from_translation(pos + Vec3::Y * (-m.min.y * scale))
            * Mat4::from_quat(Quat::from_rotation_y(yaw))
            * Mat4::from_scale(Vec3::splat(scale));
        p.instance(scene, t);
    };
    for (i, x) in [-3.0f32, 0.0, 3.0].iter().enumerate() {
        place(
            &mut scene,
            0,
            Vec3::new(*x, 0.0, -1.0 - i as f32),
            0.4 - i as f32 * 0.4,
            2.0,
        );
    }
    place(&mut scene, 1, Vec3::new(-5.0, 0.0, -5.0), 1.2, 3.0);
    place(&mut scene, 1, Vec3::new(5.5, 0.0, -4.0), -0.6, 3.0);
    let orb = scene.add_mesh(shapes::sphere(32, 24));
    for (i, c) in [[10.0, 3.0, 1.0], [1.0, 4.0, 12.0], [3.0, 12.0, 4.0]]
        .iter()
        .enumerate()
    {
        let m = scene.add_material(Material {
            base_color: [0.0, 0.0, 0.0, 1.0],
            emissive: *c,
            ..Default::default()
        });
        scene.add_instance(
            orb,
            m,
            Mat4::from_translation(Vec3::new(-2.0 + i as f32 * 2.2, 2.6, 0.8))
                * Mat4::from_scale(Vec3::splat(0.35)),
        );
    }
    scene.lighting.lights = vec![
        LightDesc {
            kind: LightKind::Spot {
                direction: Vec3::new(0.2, -1.0, -0.3),
                angle_degrees: 30.0,
                penumbra: 0.4,
            },
            position: Vec3::new(-1.0, 7.0, 2.0),
            color: Vec3::new(1.0, 0.9, 0.75),
            intensity: 120.0,
            range: 20.0,
            radius: 0.0,
            cast_shadows: true,
            mobility: og_render::LightMobility::Movable,
        },
        LightDesc {
            position: Vec3::new(4.0, 1.5, -1.5),
            color: Vec3::new(0.3, 0.6, 1.0),
            intensity: 10.0,
            range: 9.0,
            cast_shadows: true,
            ..Default::default()
        },
        LightDesc {
            position: Vec3::new(-4.5, 1.0, 0.5),
            color: Vec3::new(1.0, 0.3, 0.1),
            intensity: 6.0,
            range: 6.0,
            ..Default::default()
        },
    ];
    let sun = Vec3::new(-0.7, 0.3, -0.5);
    scene.lighting.light = DirectionalLight {
        direction_to_light: sun,
        color: Vec3::new(1.0, 0.75, 0.5),
        ..Default::default()
    };
    scene.lighting.environment = Environment {
        sky: ProceduralSky {
            sun_direction: sun,
            sun_color: Vec3::new(1.0, 0.7, 0.45),
            look: None,
        },
        background: Background::Sky,
        ..Environment::default()
    };
    scene.frame.camera = Camera {
        position: Vec3::new(0.5, 3.2, 9.0),
        target: Vec3::new(0.0, 1.3, -1.5),
        ..Default::default()
    };
    // A world-space title and a swirl of sprites in the xy plane, facing
    // the camera.
    let font = crate::scenes::load_font(&mut scene)?;
    scene.sprite.texts.push(Text {
        position: Vec3::new(-3.1, 4.3, -2.0),
        size: 0.8,
        color: [2.4, 0.9, 0.25, 1.0],
        ..font.text("Origin Engine 原点引擎")
    });
    let [disc, _, ring] = crate::scenes::sprite_textures(&mut scene);
    for i in 0..40 {
        let a = i as f32 * 0.9;
        scene.add_sprite(Sprite {
            texture: Some(if i % 3 == 0 { ring } else { disc }),
            position: Vec3::new(
                a.cos() * (2.0 + i as f32 * 0.12),
                3.0 + (a * 1.7).sin() * 0.8,
                -2.5,
            ),
            size: Vec2::splat(0.18 + (i % 4) as f32 * 0.05),
            color: [2.0, 1.4, 0.6, 0.8],
            ..Default::default()
        });
    }
    Ok(scene)
}

/// The camp's effects: the campfire and its light, the decals, the beam,
/// the wisps' trails and the grading stack, every clock at [`START_TICK`].
fn effects(scene: &mut RenderScene) {
    let fire = campfire(scene);
    logs(scene, Vec3::new(1.4, 0.0, 1.4));
    light_campfire(scene, &fire, Vec3::new(1.4, 0.0, 1.4), 100);
    scene.lighting.lights.push(LightDesc {
        kind: LightKind::Point,
        position: Vec3::new(1.4, 0.6, 1.4),
        color: Vec3::new(1.0, 0.55, 0.25),
        intensity: 5.0,
        range: 7.0,
        radius: 0.0,
        cast_shadows: false,
        mobility: og_render::LightMobility::Movable,
    });
    let sheet = Some(decal_sheet(scene));
    for (p, s, r) in [
        (Vec3::new(-5.0, 0.0, -5.0), 4.0, 0.2),
        (Vec3::new(5.5, 0.0, -4.0), 3.6, 1.3),
        (Vec3::new(1.4, 0.0, 1.4), 2.2, 0.0),
    ] {
        scene.effects.decals.push(Decal {
            texture: sheet,
            uv_rect: DECAL_SCORCH,
            ..Decal::on_surface(p, Vec3::Y, Vec2::splat(s), 0.8, r)
        });
    }
    scene.effects.decals.push(Decal {
        texture: sheet,
        uv_rect: DECAL_RUNE,
        emissive: Vec3::new(0.8, 2.0, 3.0),
        ..Decal::on_surface(
            Vec3::new(-1.6, 0.0, 2.4),
            Vec3::Y,
            Vec2::splat(1.6),
            0.4,
            0.5,
        )
    });
    let beam_tex = beam_texture(scene);
    scene.effects.beams.push(Beam {
        start: Vec3::new(-4.4, 0.9, -4.8),
        end: Vec3::new(5.0, 0.9, -3.8),
        width: 0.18,
        color: [0.8, 2.4, 5.0, 1.0],
        texture: Some(beam_tex),
        uv: RibbonUv::Tile { length: 1.0 / 0.8 },
        scroll: 1.5,
        ..Default::default()
    });
    for (i, c) in [[1.0, 0.45, 0.2], [0.3, 0.7, 1.0]].iter().enumerate() {
        let style = scene.add_trail_style(TrailStyle {
            lifetime: 0.7,
            min_distance: 0.02,
            width: Curve::new(&[(0.0, 0.12), (1.0, 0.0)]),
            color: ColorCurve::new(&[
                (0.0, [c[0] * 5.0, c[1] * 5.0, c[2] * 5.0, 1.0]),
                (1.0, [c[0], c[1], c[2], 0.0]),
            ]),
            ..Default::default()
        });
        scene.effects.trails.push(Trail {
            id: 200 + i as u64,
            style,
            position: wisp(i, START_TICK),
            drawn: Vec3::ZERO,
            tick: START_TICK,
        });
    }
    crate::fx_scenes::grade(scene);
    tick_all(scene, START_TICK);
}

/// Wisp `i`'s place at `tick`: circling over the fire, bobbing.
fn wisp(i: usize, tick: u64) -> Vec3 {
    let t = tick as f32 / 60.0;
    let a = t * 2.2 + i as f32 * std::f32::consts::PI;
    Vec3::new(
        -0.2 + a.cos() * 1.3,
        2.6 + (t * 3.0 + i as f32).sin() * 0.3,
        0.8 + a.sin() * 1.3,
    )
}

/// The camp's per-frame update: its clocks and the wisps.
fn update(scene: &mut RenderScene, frame: u32) {
    let tick = START_TICK + frame as u64;
    tick_all(scene, tick);
    for (i, t) in scene.effects.trails.iter_mut().enumerate() {
        t.position = wisp(i, tick);
    }
}

/// A HUD in the screen-space overlay, 1280×720 CSS pixels at `scale` 0
/// (fit to the output): a panel with a title and a health bar (exact
/// token-like colours), a marker turned 30°, a list scrolled 23 px in a
/// 260×150 clip (its first and last rows and their text cut at the
/// edges), and a crosshair at the centre.
fn hud(scene: &mut RenderScene) -> Result<(), String> {
    let font = crate::scenes::load_font(scene)?;
    let mut o = og_render::Overlay::new(1280.0, 720.0, 0.0);
    let solid = |x: f32, y: f32, w: f32, h: f32, color: [f32; 4], layer: i32| Sprite {
        texture: None,
        position: Vec3::new(x, y, 0.0),
        size: Vec2::new(w, h),
        anchor: Vec2::ZERO,
        color,
        layer,
        ..Default::default()
    };
    let text = |s: &str, x: f32, y: f32, size: f32, color: [f32; 4], layer: i32| Text {
        position: Vec3::new(x, y, 0.0),
        size,
        color,
        layer,
        ..font.text(s)
    };
    let panel = [0.02, 0.02, 0.025, 0.85];
    o.sprites.push(solid(24.0, 24.0, 320.0, 120.0, panel, 0));
    o.texts.push(text(
        "Origin 原点",
        44.0,
        64.0,
        30.0,
        [1.0, 1.0, 1.0, 1.0],
        1,
    ));
    o.sprites
        .push(solid(44.0, 92.0, 280.0, 20.0, [0.1, 0.1, 0.1, 1.0], 1));
    o.sprites
        .push(solid(44.0, 92.0, 196.0, 20.0, [0.9, 0.18, 0.05, 1.0], 2));
    o.texts.push(text(
        "HP 70/100",
        48.0,
        132.0,
        16.0,
        [0.8, 0.8, 0.8, 1.0],
        1,
    ));
    o.sprites.push(Sprite {
        anchor: Vec2::splat(0.5),
        rotation: 30f32.to_radians(),
        ..solid(1180.0, 90.0, 60.0, 60.0, [1.0, 0.73, 0.0, 1.0], 0)
    });
    let clip = o.add_clip([980.0, 300.0, 260.0, 150.0]);
    o.sprites.push(solid(980.0, 300.0, 260.0, 150.0, panel, 0));
    for row in 0..5 {
        let y = 300.0 - 23.0 + row as f32 * 44.0;
        o.sprites.push(Sprite {
            clip: Some(clip),
            ..solid(988.0, y, 244.0, 38.0, [0.2, 0.22, 0.26, 1.0], 1)
        });
        o.texts.push(Text {
            clip: Some(clip),
            ..text(&format!("Item {row}"), 1000.0, y + 27.0, 20.0, [1.0; 4], 2)
        });
    }
    o.sprites
        .push(solid(638.0, 348.0, 4.0, 24.0, [1.0, 1.0, 1.0, 0.9], 0));
    o.sprites
        .push(solid(628.0, 358.0, 24.0, 4.0, [1.0, 1.0, 1.0, 0.9], 0));
    scene.ui.overlay = Some(o);
    Ok(())
}
