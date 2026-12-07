//! `showcase-stylised`: Art-directed cel/ink-comic duel courtyard visual
//! benchmark — tiered stone arena steps & columns framed by a ceremonial
//! torii gate, dramatic cool-sky / warm-rim three-point lighting, hard
//! four-band toon shading with deep indigo shadows and crisp ink outlines,
//! two grounded rival duelists in opposing combat stance, readable blade
//! slash ribbons, an emissive impact flash & spark burst, a glowing
//! ground rune decal, and a sharp post-UI comic HUD.

use crate::registry::GfxScene;
use crate::stage::clock::tick_all;
use crate::stage::kit;
use crate::stage::light::physical_light_under;
use crate::stage::mesh::{glow, put};
use crate::stage::textures::{DECAL_RUNE, DECAL_SCORCH, decal_sheet, spark_texture};
use glam::{Mat4, Quat, Vec2, Vec3};
use og_render::{
    Bloom, Burst, Camera, ColorCurve, ColorSpace, Curve, Decal, EmitterShape, FxLook, Ink,
    LightDesc, LightKind, LightMobility, MaterialStyle, Mips, Outline, Overlay, ParticleAlign,
    ParticleEmitter, ParticleSystem, Projection, RenderScene, Ribbon, RibbonPoint, RibbonUv,
    Sprite, StandardMaterial, Text, TextureData, TextureFilter, TextureHandle, UiMode, UiShape,
    shapes,
};

const ARENA_Y: f32 = 0.72;
const CLASH_POS: Vec3 = Vec3::new(0.05, ARENA_Y + 1.24, 0.05);
const INK_COLOR: [f32; 3] = [0.025, 0.02, 0.045];
const START_TICK: u64 = 18;

/// Four-band hard cel-shading ramp, cool shadow to bright highlight.
fn toon_ramp(scene: &mut RenderScene) -> TextureHandle {
    let rgba: Vec<u8> = [38u8, 38, 108, 108, 188, 188, 255, 255]
        .into_iter()
        .flat_map(|v| [v, v, v, 255])
        .collect();
    let h = scene.add_texture(TextureData {
        width: 8,
        height: 1,
        rgba,
        color_space: ColorSpace::Linear,
        mips: Mips::None,
    });
    scene.set_texture_filter(h, TextureFilter::Nearest);
    h
}

/// Builds the tiered stone duel arena, steps, colonnade, torii gate & lanterns.
fn add_duel_arena(scene: &mut RenderScene) -> Vec<Vec3> {
    kit::hills(scene, None);
    let outer_mat = kit::surface_tinted(scene, "cobbles", [0.68, 0.72, 0.80]);
    let outer = scene.add_mesh(kit::slab(Vec2::splat(-36.0), Vec2::splat(36.0), 0.0, 3.2));
    scene.add_instance(outer, outer_mat, Mat4::IDENTITY);

    let tier_stone = kit::surface_tinted(scene, "stone", [0.76, 0.78, 0.86]);
    let arena_stone = kit::surface_tinted(scene, "stone", [0.92, 0.90, 0.86]);
    let trim_gold = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(0.88, 0.68, 0.28),
        roughness: 0.42,
        metalness: 0.35,
        ..Default::default()
    });

    // Three stepped arena tiers (y = 0..0.24, 0.24..0.48, 0.48..ARENA_Y).
    for (half, y0, y1, mat, tile) in [
        (9.6_f32, -0.1, 0.24, tier_stone, 2.6),
        (7.4, 0.24, 0.48, tier_stone, 2.4),
        (5.4, 0.48, ARENA_Y, arena_stone, 2.2),
    ] {
        let m = scene.add_mesh(kit::block(
            Vec3::new(-half, y0, -half),
            Vec3::new(half, y1, half),
            tile,
        ));
        scene.add_instance(m, mat, Mat4::IDENTITY);
    }

    // Gold inlaid border trim framing the inner duel ring on Tier 3.
    let strip_x = scene.add_mesh(shapes::cuboid(Vec3::new(10.2, 0.025, 0.16)));
    let strip_z = scene.add_mesh(shapes::cuboid(Vec3::new(0.16, 0.025, 10.2)));
    for s in [-5.05_f32, 5.05] {
        scene.add_instance(
            strip_x,
            trim_gold,
            Mat4::from_translation(Vec3::new(0.0, ARENA_Y + 0.012, s)),
        );
        scene.add_instance(
            strip_z,
            trim_gold,
            Mat4::from_translation(Vec3::new(s, ARENA_Y + 0.012, 0.0)),
        );
    }

    // Ceremonial front approach steps & rear flank parapet walls.
    for (z0, z1, y1) in [(5.4, 6.2, 0.60), (6.2, 7.0, 0.48), (7.0, 8.0, 0.36)] {
        let m = scene.add_mesh(kit::block(
            Vec3::new(-2.8, 0.0, z0),
            Vec3::new(2.8, y1, z1),
            1.6,
        ));
        scene.add_instance(m, arena_stone, Mat4::IDENTITY);
    }
    for (x0, x1) in [(-9.5, -3.2), (3.2, 9.5)] {
        let m = scene.add_mesh(kit::block(
            Vec3::new(x0, 0.24, -9.5),
            Vec3::new(x1, 1.35, -8.8),
            1.6,
        ));
        scene.add_instance(m, tier_stone, Mat4::IDENTITY);
    }

    // Horseshoe colonnade & ceremonial Torii gate (every prop strictly grounded).
    let column = kit::prop(scene, "column");
    for (pos, yaw, h) in [
        (Vec3::new(-5.9, 0.48, -5.9), 0.2, 5.4),
        (Vec3::new(5.9, 0.48, -5.9), -0.2, 5.4),
        (Vec3::new(-6.6, 0.48, -1.6), 0.1, 4.9),
        (Vec3::new(6.6, 0.48, -1.6), -0.1, 4.9),
        (Vec3::new(8.2, 0.24, 2.4), -0.35, 4.5),
    ] {
        column.place(scene, pos, yaw, h);
    }
    kit::prop(scene, "column_broken").place(scene, Vec3::new(-8.2, 0.24, 2.4), 0.55, 2.75);
    kit::prop(scene, "torii").place(scene, Vec3::new(0.0, 0.24, -8.2), 0.0, 6.8);

    // Flanking stone lanterns grounded on Tier 1 (return firebox centers to light later).
    let toro = kit::prop(scene, "toro");
    [-4.9_f32, 4.9]
        .into_iter()
        .map(|x| {
            crate::stage::court::toro(
                scene,
                &toro,
                Vec3::new(x, 0.24, 6.2),
                x.signum() * -0.35,
                2.05,
            )
        })
        .collect()
}

/// Places a sculpted katana/duel blade oriented along `dir` from `grip`.
fn add_duel_blade(scene: &mut RenderScene, grip: Vec3, dir: Vec3, color: Vec3, emissive: Vec3) {
    let dir = dir.normalize();
    let rot = Quat::from_rotation_arc(Vec3::Y, dir);
    let ink = Vec3::from(INK_COLOR);
    let parts = [
        (
            Vec3::new(0.055, 0.38, 0.055),
            grip - dir * 0.18,
            StandardMaterial {
                color: Vec3::new(0.12, 0.10, 0.14),
                roughness: 0.7,
                outlineColor: ink,
                outlineWidth: 2.0,
                ..Default::default()
            },
        ),
        (
            Vec3::new(0.22, 0.04, 0.12),
            grip + dir * 0.02,
            StandardMaterial {
                color: Vec3::new(0.92, 0.72, 0.26),
                roughness: 0.35,
                metalness: 0.5,
                outlineColor: ink,
                outlineWidth: 2.0,
                ..Default::default()
            },
        ),
        (
            Vec3::new(0.065, 1.55, 0.022),
            grip + dir * 0.80,
            StandardMaterial {
                color,
                roughness: 0.25,
                metalness: 0.65,
                emissive,
                emissiveIntensity: 2.2,
                outlineColor: ink,
                outlineWidth: 2.2,
                ..Default::default()
            },
        ),
    ];
    for (size, pos, mat) in parts {
        put(
            scene,
            shapes::cuboid(size),
            mat,
            Mat4::from_rotation_translation(rot, pos),
        );
    }
}

/// Places two grounded duelists in opposing blade-clash stance on Tier 3.
fn place_duelists(scene: &mut RenderScene, ramp: TextureHandle) -> Result<(), String> {
    let model = crate::stage::models::load("trickster.glb")?;
    let scale = 2.05 / (model.max - model.min).max_element().max(1e-3);
    let foot_y = ARENA_Y - model.min.y * scale;
    let ink = Vec3::from(INK_COLOR);

    let hero_pos = Vec3::new(-1.85, foot_y, 0.52);
    let rival_pos = Vec3::new(1.85, foot_y, -0.44);
    let d = rival_pos - hero_pos;
    let base_yaw = crate::stage::models::TRICKSTER_TO_Z;

    let fighters = [
        (
            hero_pos,
            base_yaw + d.x.atan2(d.z) - 0.18,
            Vec3::new(0.55, 0.82, 1.15),
            Vec3::new(1.0, 0.86, 0.45),
            0.0_f32,
            Vec3::new(-1.12, ARENA_Y + 1.08, 0.36),
            Vec3::new(0.25, 0.22, -0.1),
            Vec3::new(0.75, 0.92, 1.0),
            Vec3::new(0.25, 0.85, 1.4),
        ),
        (
            rival_pos,
            base_yaw + (-d.x).atan2(-d.z) + 0.22,
            Vec3::new(1.18, 0.42, 0.42),
            Vec3::new(1.0, 0.55, 0.35),
            0.24_f32,
            Vec3::new(1.18, ARENA_Y + 1.02, -0.26),
            Vec3::new(-0.22, 0.28, 0.12),
            Vec3::new(1.0, 0.62, 0.56),
            Vec3::new(1.5, 0.25, 0.2),
        ),
    ];

    for (pos, yaw, tint, rim, flash, grip, aim_bias, blade_col, blade_glow) in fighters {
        let parts = model.add_to(scene);
        for &(_, mat) in &parts.parts {
            let mut m = *scene.standard_material(mat).expect("duelist material");
            m.color *= tint;
            m.toon = 1;
            m.gradientMap = ramp.slot();
            m.rimColor = rim;
            m.rimIntensity = 0.62;
            m.rimPower = 2.6;
            m.flash = flash;
            m.flashColor = Vec3::new(1.0, 0.92, 0.78);
            m.outlineColor = ink;
            m.outlineWidth = 2.6;
            scene.set_standard_material(mat, m);
        }
        parts.instance(
            scene,
            Mat4::from_translation(pos)
                * Mat4::from_rotation_y(yaw)
                * Mat4::from_scale(Vec3::splat(scale)),
        );
        add_duel_blade(
            scene,
            grip,
            CLASH_POS - grip + aim_bias,
            blade_col,
            blade_glow,
        );
    }
    Ok(())
}

/// Pushes a curved emissive blade-slash ribbon arc.
#[allow(clippy::too_many_arguments)]
fn push_slash_ribbon(
    scene: &mut RenderScene,
    pivot: Vec3,
    tilt_z: f32,
    ang0: f32,
    span: f32,
    radius: f32,
    max_width: f32,
    color_fn: impl Fn(f32, f32) -> [f32; 4],
) {
    let n = 40usize;
    let rot = Quat::from_rotation_z(tilt_z);
    let points = (0..n)
        .map(|k| {
            let f = k as f32 / (n - 1) as f32;
            let a = ang0 + f * span;
            let local = Vec3::new(
                a.cos() * radius,
                a.sin() * radius * 0.45,
                a.sin() * radius * 0.85,
            );
            let env = (f * std::f32::consts::PI).sin().powf(0.68);
            RibbonPoint {
                position: pivot + rot * local,
                width: 0.03 + max_width * env,
                color: color_fn(f, env),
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
}

/// Adds the glowing ground duel rune decal, sweeping hero & rival slash
/// ribbons, star impact flash, and radial spark burst.
fn add_combat_vfx(scene: &mut RenderScene) {
    // 1. Ground scorch & glowing arcane duel circle on the arena floor.
    let sheet = Some(decal_sheet(scene));
    scene.effects.decals.push(Decal {
        texture: sheet,
        uv_rect: DECAL_SCORCH,
        roughness: 0.92,
        ..Decal::on_surface(
            Vec3::new(0.05, ARENA_Y, 0.05),
            Vec3::Y,
            Vec2::splat(2.3),
            0.4,
            0.4,
        )
    });
    scene.effects.decals.push(Decal {
        texture: sheet,
        uv_rect: DECAL_RUNE,
        emissive: Vec3::new(0.45, 1.85, 3.6),
        roughness: 0.3,
        ..Decal::on_surface(
            Vec3::new(0.0, ARENA_Y, 0.05),
            Vec3::Y,
            Vec2::splat(4.8),
            0.45,
            0.22,
        )
    });

    // 2. Intersecting azure-gold hero slash, hot afterimage edge & crimson parry ribbons.
    push_slash_ribbon(
        scene,
        Vec3::new(-1.35, ARENA_Y + 1.15, 0.35),
        0.28,
        -2.15,
        2.75,
        2.05,
        0.44,
        |f, env| {
            [
                0.35 + 3.4 * f * f,
                1.2 + 1.8 * f,
                3.6 - 2.2 * f * f,
                0.95 * env,
            ]
        },
    );
    push_slash_ribbon(
        scene,
        Vec3::new(-1.35, ARENA_Y + 1.19, 0.35),
        0.28,
        -1.75,
        2.35,
        2.22,
        0.12,
        |f, env| [4.2 * f, 3.6 * f + 0.6, 2.2 + 1.8 * (1.0 - f), env],
    );
    push_slash_ribbon(
        scene,
        Vec3::new(1.42, ARENA_Y + 1.05, -0.25),
        -0.34,
        0.75,
        2.15,
        1.78,
        0.34,
        |f, env| {
            [
                3.8 * (0.4 + 0.6 * f),
                0.35 + 0.9 * f * f,
                0.28 + 0.3 * f,
                0.9 * env,
            ]
        },
    );

    // 3. Crisp comic star-flash core at the exact blade clash.
    put(
        scene,
        shapes::sphere(18, 12),
        glow(Vec3::new(1.0, 0.92, 0.62), 6.5),
        Mat4::from_translation(CLASH_POS) * Mat4::from_scale(Vec3::splat(0.22)),
    );
    for (ang, len, thick) in [
        (0.32_f32, 1.45, 0.065),
        (1.89, 1.05, 0.055),
        (1.10, 0.72, 0.04),
    ] {
        put(
            scene,
            shapes::cuboid(Vec3::new(thick, len, thick)),
            glow(Vec3::new(1.0, 0.85, 0.42), 5.2),
            Mat4::from_rotation_translation(Quat::from_rotation_z(ang), CLASH_POS),
        );
    }

    // 4. Velocity-stretched radial clash spark burst.
    let spark = spark_texture(scene);
    let burst = scene.add_emitter(ParticleEmitter {
        max_particles: 160,
        shape: EmitterShape::Sphere {
            radius: 0.14,
            surface: false,
        },
        rate: 85.0,
        bursts: vec![Burst::once(0.0, 48)],
        lifetime: [0.35, 0.65],
        speed: [3.2, 6.4],
        size: [0.06, 0.12],
        size_over_life: Curve::new(&[(0.0, 1.1), (0.65, 0.65), (1.0, 0.0)]),
        color_over_life: ColorCurve::new(&[
            (0.0, [1.0, 0.96, 0.78, 1.0]),
            (0.45, [1.0, 0.68, 0.22, 1.0]),
            (1.0, [0.35, 0.85, 1.0, 0.0]),
        ]),
        color: [6.0, 4.2, 1.8, 1.0],
        gravity: Vec3::new(0.0, -5.5, 0.0),
        drag: 1.4,
        texture: Some(spark),
        align: ParticleAlign::Velocity { stretch: 0.045 },
        look: Some(FxLook::EMISSIVE),
        ..Default::default()
    });
    scene.effects.particles.push(ParticleSystem::new(
        1,
        burst,
        Mat4::from_translation(CLASH_POS),
        7,
        0,
    ));
}

/// Adds the crisp stylised combat HUD overlay (health bars, timer & combo badge).
fn add_duel_hud(scene: &mut RenderScene) -> Result<(), String> {
    let font = crate::stage::text::load_font(scene)?;
    let mut o = Overlay::new(1280.0, 720.0, 0.0);

    let ink_bg = [0.04, 0.035, 0.075, 0.88];
    let gold = [0.98, 0.80, 0.24, 1.0];
    let track = [0.10, 0.10, 0.16, 0.95];

    let rect = |o: &mut Overlay, r: [f32; 4], radius: f32, color: [f32; 4], layer: i32| {
        let mut s = UiShape::rect(r, radius, color);
        s.layer = layer;
        o.ui.shapes.push(s);
    };
    let card = |o: &mut Overlay, r: [f32; 4], radius: f32, border: [f32; 4], layer: i32| {
        rect(o, r, radius, ink_bg, layer);
        let mut stroke = UiShape::rect(r, radius, border);
        stroke.mode = UiMode::Stroke(og_render::UiStroke {
            width: 2.5,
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

    // Left hero vitals card.
    card(
        &mut o,
        [28.0, 22.0, 444.0, 82.0],
        8.0,
        [0.32, 0.82, 1.0, 0.92],
        0,
    );
    o.texts.push(text(
        "KAZE  ·  AZURE BLADE",
        48.0,
        48.0,
        16.0,
        [0.76, 0.94, 1.0, 1.0],
        2,
    ));
    rect(&mut o, [48.0, 58.0, 404.0, 16.0], 4.0, track, 2);
    rect(
        &mut o,
        [48.0, 58.0, 340.0, 16.0],
        4.0,
        [0.22, 0.78, 1.0, 1.0],
        3,
    );
    rect(&mut o, [48.0, 80.0, 290.0, 9.0], 3.0, gold, 3);

    // Center round & timer emblem.
    card(&mut o, [548.0, 22.0, 184.0, 68.0], 14.0, gold, 0);
    o.texts.push(text("ROUND 2", 602.0, 46.0, 14.0, gold, 2));
    o.texts
        .push(text("47", 622.0, 79.0, 30.0, [1.0, 0.98, 0.92, 1.0], 2));

    // Right rival vitals card with white damage-flash trailing segment.
    card(
        &mut o,
        [808.0, 22.0, 444.0, 82.0],
        8.0,
        [1.0, 0.34, 0.32, 0.92],
        0,
    );
    o.texts.push(text(
        "KURO  ·  CRIMSON ONI",
        1032.0,
        48.0,
        16.0,
        [1.0, 0.76, 0.74, 1.0],
        2,
    ));
    rect(&mut o, [828.0, 58.0, 404.0, 16.0], 4.0, track, 2);
    rect(
        &mut o,
        [942.0, 58.0, 290.0, 16.0],
        4.0,
        [1.0, 0.94, 0.80, 0.95],
        3,
    );
    rect(
        &mut o,
        [996.0, 58.0, 236.0, 16.0],
        4.0,
        [0.94, 0.22, 0.24, 1.0],
        4,
    );
    rect(
        &mut o,
        [1018.0, 80.0, 214.0, 9.0],
        3.0,
        [1.0, 0.56, 0.22, 1.0],
        3,
    );

    // Bottom-right comic combo badge.
    card(
        &mut o,
        [1020.0, 586.0, 232.0, 102.0],
        10.0,
        [0.02, 0.015, 0.04, 1.0],
        0,
    );
    o.sprites.push(Sprite {
        texture: None,
        position: Vec3::new(1020.0, 586.0, 0.0),
        size: Vec2::new(8.0, 102.0),
        anchor: Vec2::ZERO,
        color: gold,
        layer: 2,
        ..Default::default()
    });
    o.texts.push(text("12 HIT", 1044.0, 642.0, 42.0, gold, 3));
    o.texts.push(text(
        "CLASH BREAK!",
        1046.0,
        672.0,
        17.0,
        [0.45, 0.92, 1.0, 1.0],
        3,
    ));

    scene.ui.overlay = Some(o);
    Ok(())
}

/// Builds the cel/ink-comic duel courtyard showcase (`showcase-stylised`).
pub(super) fn showcase_stylised(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();

    // 1. Tiered stone duel arena, columns, torii gate & stone lanterns.
    let lantern_fires = add_duel_arena(&mut scene);

    // 2. Apply hard four-band cel-shading + ink outlines to courtyard geometry.
    let ramp = toon_ramp(&mut scene);
    for h in scene.material_handles() {
        let mut m = *scene.standard_material(h).expect("a live material");
        m.toon = 1;
        m.gradientMap = ramp.slot();
        m.rimColor = Vec3::new(1.0, 0.80, 0.44);
        m.rimIntensity = 0.35;
        m.rimPower = 3.2;
        m.outlineColor = Vec3::from(INK_COLOR);
        m.outlineWidth = 1.8;
        scene.set_standard_material(h, m);
    }
    for fire in lantern_fires {
        crate::stage::court::light_toro(&mut scene, fire, 8.0, false);
    }

    // 3. Two grounded rival duelists in opposing blade-clash stance + VFX.
    place_duelists(&mut scene, ramp)?;
    add_combat_vfx(&mut scene);

    // 4. Dramatic cool-sky / warm-rim three-point lighting rig.
    physical_light_under(&mut scene, Vec3::new(-0.56, 0.44, -0.70).normalize());
    scene.lighting.light.max_shadow_distance = 60.0;
    scene.lighting.lights.extend([
        LightDesc {
            kind: LightKind::Spot {
                direction: Vec3::new(-0.58, -0.62, 0.52).normalize(),
                angle_degrees: 42.0,
                penumbra: 0.45,
            },
            position: Vec3::new(6.8, 7.4, -5.6),
            color: Vec3::new(1.0, 0.72, 0.34),
            intensity: 165.0,
            range: 24.0,
            radius: 0.25,
            cast_shadows: true,
            mobility: LightMobility::Movable,
        },
        LightDesc {
            position: Vec3::new(-5.8, 4.4, 5.2),
            color: Vec3::new(0.32, 0.64, 1.0),
            intensity: 26.0,
            range: 18.0,
            radius: 0.3,
            ..Default::default()
        },
        LightDesc {
            position: CLASH_POS,
            color: Vec3::new(1.0, 0.86, 0.56),
            intensity: 24.0,
            range: 9.0,
            radius: 0.15,
            ..Default::default()
        },
    ]);

    // 5. Global cel-comic MaterialStyle, screen-space ink, outline & bloom.
    scene.look.stylise.material = MaterialStyle {
        toon: true,
        gradient_map: Some(ramp),
        shadow_tint: [0.16, 0.17, 0.42],
        shadow_tint_amount: 0.65,
        shadow_darkness: 0.10,
        rim_color: [1.0, 0.78, 0.42],
        rim_intensity: 0.52,
        rim_power: 2.8,
        outline_color: INK_COLOR,
        outline_width: 2.0,
        toon_ambient: 0.25,
        toon_softness: 0.08,
        ..Default::default()
    };
    scene.look.stylise.ink = Some(Ink {
        threshold: 0.24,
        width: 1.35,
        color: INK_COLOR,
        depth: 0.85,
        depth_threshold: 0.035,
        normal_threshold: 0.36,
    });
    scene.look.post.outline = Some(Outline {
        color: [INK_COLOR[0], INK_COLOR[1], INK_COLOR[2], 1.0],
        width: 1.8,
        depth_threshold: 0.04,
        normal_threshold: 0.38,
    });
    scene.look.post.bloom = Some(Bloom {
        intensity: 0.45,
        ..Default::default()
    });

    // 6. Post-UI fighting-game HUD overlay & heroic low-angle duel camera.
    add_duel_hud(&mut scene)?;
    scene.frame.camera = Camera {
        position: Vec3::new(0.35, 2.45, 8.15),
        target: Vec3::new(0.0, 1.92, -0.55),
        near: 0.15,
        far: 2500.0,
        projection: Projection::Perspective {
            fov_y_degrees: 46.0,
        },
        ..Default::default()
    };

    tick_all(&mut scene, START_TICK);
    g.scene = scene;
    g.frames = 16;
    g.update = Some(update);
    Ok(())
}

fn update(scene: &mut RenderScene, frame: u32) {
    tick_all(scene, START_TICK + frame as u64);
}
