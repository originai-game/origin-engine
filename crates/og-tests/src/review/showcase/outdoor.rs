//! `showcase` (and `showcase@hud`): Golden-hour coastal mountain valley visual
//! benchmark — sculpted multi-layer terrain, reflective coastal sea with
//! shoreline foam, `og_cover`-placed pines and boulders, swaying meadow grass,
//! volumetric cumulus clouds in a physical sky with directional sun shafts,
//! grounded headland watchtower ruins with a blazing brazier, and a clean
//! game HUD overlay in `showcase@hud`.

use crate::registry::GfxScene;
use crate::review::water::forms;
use crate::stage::campfire::{campfire, light_campfire, logs};
use crate::stage::clock::tick_all;
use crate::stage::kit;
use crate::stage::light::physical_light_under;
use crate::stage::ruins::ruined_gate;
use crate::stage::textures::{fbm, smooth, texture, tiling_fbm};
use glam::{Mat4, Vec2, Vec3};
use og_cover::fixed::{HEIGHT_UNITS, ONE, UNITS, draw16};
use og_cover::grid::{Area, place};
use og_cover::raster::{FORMAT_BYTE, FORMAT_HEIGHT, Raster, Rasters, Texels};
use og_cover::rules::{Exclusion, Ground, Layer as CoverLayer, Presence, Rule};
use og_env::ocean::Shore;
use og_render::{
    Camera, CirrusLayer, CloudLayer, Clouds, ColorSpace, Fog, Grass, GrassDraw, LightDesc,
    LightKind, Mips, Overlay, Projection, RenderScene, Sprite, Terrain, TerrainControl,
    TerrainData, TerrainLayer, Text, UiMode, UiPaint, UiShape, Wind,
};
use std::sync::Arc;

const TERRAIN_SIZE: f32 = 384.0;
const TERRAIN_SAMPLES: u32 = 257;
const CONTROL_SIZE: u32 = 256;
const START_TICK: u64 = 180;

/// Focal watchtower headland (world xz).
const HEADLAND: Vec2 = Vec2::new(-16.0, -20.0);
/// Ruined gate on the approach path toward the headland (world xz).
const GATE_AT: Vec2 = Vec2::new(-4.0, 12.0);
/// Stone brazier beside the watchtower (world xz).
const BRAZIER_AT: Vec2 = Vec2::new(-8.5, -13.5);

/// Deterministic sculpted coastal valley, headland, bay basin and alpine ridge.
fn terrain_height(x: f32, z: f32) -> f32 {
    let base_hills = (fbm(x * 0.011 + 4.2, z * 0.011 - 2.7, 4) - 0.45) * 14.0 + 3.2;

    // Gentle foreground coastal meadow around the camera (x ~ 10, z ~ 44).
    let fore_d = (Vec2::new(x, z) - Vec2::new(8.0, 44.0)).length();
    let fore_flat = 1.0 - smooth(12.0, 34.0, fore_d);

    // Sculpted rocky headland rising above the bay on the left-center.
    let head_d = ((Vec2::new(x, z) - HEADLAND) * Vec2::new(0.85, 1.0)).length();
    let headland = (1.0 - smooth(8.0, 32.0, head_d)) * 9.5;
    let plateau = (1.0 - smooth(4.0, 11.0, head_d)) * 1.4;

    // Sparkling coastal bay curving in on the right & mid-ground.
    let bay_d = ((Vec2::new(x, z) - Vec2::new(36.0, -24.0)) * Vec2::new(0.72, 1.0)).length();
    let bay = (1.0 - smooth(16.0, 56.0, bay_d)) * 12.5;
    let channel_d = ((Vec2::new(x, z) - Vec2::new(14.0, -6.0)) * Vec2::new(1.1, 0.7)).length();
    let inlet = (1.0 - smooth(8.0, 26.0, channel_d)) * 5.8;

    // Distant alpine ridge across the northern horizon (-z).
    let north = smooth(-45.0, -145.0, z);
    let ridge_noise = fbm(x * 0.015 + 1.3, z * 0.015 + 7.1, 5);
    let ridge_sharp = (1.0 - (fbm(x * 0.022 - 3.0, z * 0.022 + 2.0, 4) * 2.0 - 1.0).abs()).powi(2);
    let mountains = north * (22.0 + ridge_noise * 24.0 + ridge_sharp * 34.0);

    // Side framing ridges so the valley feels enclosed and cinematic.
    let west_rim = smooth(-34.0, -120.0, x) * 24.0 * (0.5 + 0.5 * ridge_noise);
    let east_far = smooth(58.0, 130.0, x) * smooth(10.0, -90.0, z) * 22.0;

    let raw = base_hills + headland + plateau + mountains + west_rim + east_far - bay - inlet;
    raw * (1.0 - fore_flat * 0.65) + 4.4 * (fore_flat * 0.65)
}

/// Builds the terrain heightfield and 4-layer splat control map
/// (0: meadow grass, 1: coastal sand, 2: cliff rock, 3: alpine snow).
fn build_terrain_data() -> (TerrainData, Vec<f32>, Vec<u8>) {
    let n = TERRAIN_SAMPLES;
    let at = |i: u32| (i as f32 / (n - 1) as f32 - 0.5) * TERRAIN_SIZE;
    let mut heights = Vec::with_capacity((n * n) as usize);
    for r in 0..n {
        let z = at(r);
        for c in 0..n {
            heights.push(terrain_height(at(c), z));
        }
    }

    let m = CONTROL_SIZE;
    let mut rgba = Vec::with_capacity((m * m * 4) as usize);
    let eps = 1.5;
    for r in 0..m {
        let z = ((r as f32 + 0.5) / m as f32 - 0.5) * TERRAIN_SIZE;
        for c in 0..m {
            let x = ((c as f32 + 0.5) / m as f32 - 0.5) * TERRAIN_SIZE;
            let h = terrain_height(x, z);
            let gx = (terrain_height(x + eps, z) - terrain_height(x - eps, z)) / (2.0 * eps);
            let gz = (terrain_height(x, z + eps) - terrain_height(x, z - eps)) / (2.0 * eps);
            let slope = (gx * gx + gz * gz).sqrt();
            let breakup = (fbm(x * 0.05, z * 0.05, 3) - 0.5) * 2.5;

            let sand = 1.0 - smooth(0.4, 2.6, h + breakup * 0.35);
            let snow = smooth(28.0, 40.0, h + breakup * 2.2) * (1.0 - smooth(0.65, 1.15, slope));
            let rock = (smooth(0.32, 0.72, slope) + smooth(19.0, 32.0, h) * 0.55).min(1.0)
                * (1.0 - snow * 0.7);
            let grass = (1.0 - sand).max(0.0) * (1.0 - rock).max(0.0) * (1.0 - snow).max(0.0);

            let sum = (grass + sand + rock + snow).max(1e-4);
            let b = |w: f32| ((w / sum).clamp(0.0, 1.0) * 255.0).round() as u8;
            let g0 = b(grass);
            let g1 = b(sand);
            let g2 = b(rock);
            let g3 = 255u8.saturating_sub(g0.saturating_add(g1).saturating_add(g2));
            rgba.extend_from_slice(&[g0, g1, g2, g3]);
        }
    }

    let data = TerrainData {
        heights: Arc::from(heights.as_slice()),
        control: Some(TerrainControl {
            width: m,
            height: m,
            rgba: Arc::from(rgba.as_slice()),
        }),
        ..TerrainData::flat(Vec2::splat(TERRAIN_SIZE), n, n)
    };
    (data, heights, rgba)
}

/// Procedural sand and alpine snow terrain layers paired with kit grass & rock.
fn terrain_layers(scene: &mut RenderScene) -> Vec<TerrainLayer> {
    let (grass_col, grass_nrm) = kit::layer_maps(scene, "grass");
    let (rock_col, rock_nrm) = kit::layer_maps(scene, "rock");

    let mut sand_tex = texture(256, ColorSpace::Srgb, |u, v| {
        let grain = tiling_fbm(u * 4.0, v * 4.0, 4, 0x5a1d);
        let ripple = ((u * 8.0 + grain * 0.5) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
        let l = 0.72 + 0.14 * grain + 0.05 * ripple;
        [
            (l * 218.0) as u8,
            (l * 195.0) as u8,
            (l * 155.0) as u8,
            (110.0 + grain * 100.0) as u8,
        ]
    });
    sand_tex.mips = Mips::Generate;
    let sand_col = scene.add_texture(sand_tex);

    let mut snow_tex = texture(256, ColorSpace::Srgb, |u, v| {
        let drift = tiling_fbm(u * 2.0, v * 2.0, 4, 0x5a0e);
        let l = 0.86 + 0.12 * drift;
        [
            (l * 236.0) as u8,
            (l * 242.0) as u8,
            (l * 252.0) as u8,
            (160.0 + drift * 90.0) as u8,
        ]
    });
    snow_tex.mips = Mips::Generate;
    let snow_col = scene.add_texture(snow_tex);

    vec![
        TerrainLayer {
            albedo: Some(grass_col),
            normal: Some(grass_nrm),
            roughness: 0.9,
            tile: 4.0,
            anti_tiling: 0.55,
            macro_tint: 0.5,
            macro_relief: 0.45,
            ..Default::default()
        },
        TerrainLayer {
            albedo: Some(sand_col),
            roughness: 0.88,
            tile: 6.0,
            anti_tiling: 0.4,
            ..Default::default()
        },
        TerrainLayer {
            albedo: Some(rock_col),
            normal: Some(rock_nrm),
            roughness: 0.86,
            tile: 12.0,
            anti_tiling: 0.5,
            macro_relief: 0.5,
            ..Default::default()
        },
        TerrainLayer {
            albedo: Some(snow_col),
            roughness: 0.65,
            tile: 10.0,
            anti_tiling: 0.35,
            ..Default::default()
        },
    ]
}

/// CPU texel adapter feeding `og_cover::grid::place` from the terrain height & control arrays.
struct ValleyTexels<'a> {
    heights: &'a [f32],
    control: &'a [u8],
}

impl Texels for ValleyTexels<'_> {
    fn texel(&self, raster: u32, c: u32, r: u32) -> u32 {
        match raster {
            0 => {
                let h = self.heights[(r * TERRAIN_SAMPLES + c) as usize];
                ((h * HEIGHT_UNITS as f32).floor() as i32) as u32
            }
            1 => {
                let idx = ((r * CONTROL_SIZE + c) * 4) as usize;
                u32::from(self.control[idx])
            }
            _ => {
                let idx = ((r * CONTROL_SIZE + c) * 4) as usize;
                u32::from(self.control[idx + 2])
            }
        }
    }
}

/// Places layered pines and boulders deterministically via `og_cover::grid::place`
/// with clearings around the camera sightline, headland ruins and bay.
fn place_valley_cover(scene: &mut RenderScene, heights: &[f32], control: &[u8]) {
    let h_step = f64::from(TERRAIN_SIZE) / f64::from(TERRAIN_SAMPLES - 1);
    let c_step = f64::from(TERRAIN_SIZE) / f64::from(CONTROL_SIZE);
    let h_first = -((TERRAIN_SAMPLES as i32 - 1) / 2);
    let c_first = -(CONTROL_SIZE as i32 / 2);

    let table = [
        Raster::new(
            [h_first, h_first],
            [TERRAIN_SAMPLES, TERRAIN_SAMPLES],
            [h_step, h_step],
            [0.0, 0.0],
            FORMAT_HEIGHT,
        ),
        Raster::new(
            [c_first, c_first],
            [CONTROL_SIZE, CONTROL_SIZE],
            [c_step, c_step],
            [0.5, 0.5],
            FORMAT_BYTE,
        ),
        Raster::new(
            [c_first, c_first],
            [CONTROL_SIZE, CONTROL_SIZE],
            [c_step, c_step],
            [0.5, 0.5],
            FORMAT_BYTE,
        ),
    ];
    let texels = ValleyTexels { heights, control };
    let rasters = Rasters {
        table: &table,
        texels: &texels,
    };

    let ground = Ground {
        height: Some(0),
        layers: vec![
            CoverLayer {
                control: 1,
                slope: [0, 0, 32000, 48000],
                altitude: [
                    (1.5 * HEIGHT_UNITS as f32) as i32,
                    (2.5 * HEIGHT_UNITS as f32) as i32,
                    (22.0 * HEIGHT_UNITS as f32) as i32,
                    (28.0 * HEIGHT_UNITS as f32) as i32,
                ],
            },
            CoverLayer {
                control: 2,
                slope: [0, 0, 42000, 58000],
                altitude: [
                    -(HEIGHT_UNITS as f32) as i32,
                    (0.5 * HEIGHT_UNITS as f32) as i32,
                    (30.0 * HEIGHT_UNITS as f32) as i32,
                    (36.0 * HEIGHT_UNITS as f32) as i32,
                ],
            },
        ],
        ..Default::default()
    };

    let u = |m: f32| (m * UNITS as f32).round() as i32;
    let r = |m: f32| (m * UNITS as f32).round() as u32;
    let clearings = vec![
        Exclusion::Circle {
            centre: [u(HEADLAND.x), u(HEADLAND.y)],
            radius: r(15.0),
        },
        Exclusion::Circle {
            centre: [u(GATE_AT.x), u(GATE_AT.y)],
            radius: r(12.0),
        },
        Exclusion::Circle {
            centre: [u(10.0), u(46.0)],
            radius: r(18.0),
        },
        Exclusion::Path {
            points: vec![
                [u(10.0), u(46.0)],
                [u(GATE_AT.x), u(GATE_AT.y)],
                [u(HEADLAND.x), u(HEADLAND.y)],
            ],
            width: r(14.0),
        },
    ];

    let rules = [
        // Rule 0: Tall coastal pines in layered woodland groves.
        Rule {
            kind: 0,
            seed: 0x10a7,
            radius: [r(6.8), r(10.5)],
            rounds: 4,
            priority: 2,
            footprint: r(3.4),
            presence: Some(Presence {
                layers: 1 << 0,
                edge: 256,
            }),
            exclude: clearings.clone(),
            ..Default::default()
        },
        // Rule 1: Weathered coastal & ridge boulders.
        Rule {
            kind: 1,
            seed: 0x20b9,
            radius: [r(8.5), r(13.0)],
            rounds: 3,
            priority: 1,
            footprint: r(2.0),
            presence: Some(Presence {
                layers: (1 << 0) | (1 << 1),
                edge: 128,
            }),
            exclude: vec![
                Exclusion::Circle {
                    centre: [u(HEADLAND.x), u(HEADLAND.y)],
                    radius: r(9.5),
                },
                Exclusion::Circle {
                    centre: [u(10.0), u(46.0)],
                    radius: r(10.0),
                },
            ],
            ..Default::default()
        },
    ];

    let area = Area {
        lo: [u(-110.0), u(-110.0)],
        hi: [u(110.0), u(72.0)],
    };
    let placed = place(&ground, &rules, &rasters, area, area).unwrap_or_default();

    let pine = kit::prop(scene, "pine");
    let boulder = kit::boulder(scene);
    for copy in placed {
        let x = copy.x as f32 / UNITS as f32;
        let z = copy.z as f32 / UNITS as f32;
        let y = terrain_height(x, z);
        if y < 0.8 {
            continue;
        }
        let yaw = (draw16(copy.draw, 0) as f32 / ONE as f32) * std::f32::consts::TAU;
        let s01 = draw16(copy.draw, 1) as f32 / ONE as f32;
        if copy.rule == 0 {
            if y < 2.2 || y > 24.0 {
                continue;
            }
            let h = 9.0 + s01 * 7.5;
            pine.place(scene, Vec3::new(x, y - 0.35, z), yaw, h);
        } else {
            let h = 0.9 + s01 * 1.9;
            boulder.place(scene, Vec3::new(x, y - h * 0.28, z), yaw, h);
        }
    }
}

/// Builds the golden-hour coastal valley showcase scene.
pub(super) fn showcase(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();

    // 1. Sculpted terrain + multi-layer PBR blending + meadow grass.
    let (terrain_data, heights, control) = build_terrain_data();
    let terrain_handle = scene.add_terrain(terrain_data);
    let layers = terrain_layers(&mut scene);
    scene.world.terrains.push(Terrain {
        layers,
        height_blend: 0.65,
        fade_in: false,
        ..Terrain::new(terrain_handle)
    });
    scene.world.grass.push(GrassDraw {
        terrain: 0,
        grass: Grass {
            layers: 1 << 0,
            ..Default::default()
        },
    });

    // 2. Reflective coastal sea with exact seabed depth for shoreline foam & refraction.
    let cell = TERRAIN_SIZE / (TERRAIN_SAMPLES - 1) as f32;
    let seabed_depth: Vec<f32> = heights.iter().map(|&h| -h).collect();
    let shore = Shore::new(
        Vec2::splat(-TERRAIN_SIZE * 0.5),
        cell,
        TERRAIN_SAMPLES,
        TERRAIN_SAMPLES,
        &seabed_depth,
    )
    .ok_or_else(|| "coastal shore: invalid grid dimensions".to_string())?;
    scene.world.water.push(forms::with_shore(
        forms::sea(forms::wind_sea(Vec2::new(3.6, -2.8))),
        shore,
    ));

    // 3. Deterministically placed pines & boulders via og_cover (zero floating).
    place_valley_cover(&mut scene, &heights, &control);

    // 4. Focal headland architecture: watchtower, ruined approach gate, blazing brazier.
    let ground_at = |p: Vec2| Vec3::new(p.x, terrain_height(p.x, p.y), p.y);
    let tower_pos = ground_at(HEADLAND) - Vec3::Y * 0.6;
    kit::prop(&mut scene, "watchtower").place(&mut scene, tower_pos, 0.72, 20.0);

    let approach_facing = (HEADLAND.x - GATE_AT.x).atan2(HEADLAND.y - GATE_AT.y);
    ruined_gate(&mut scene, ground_at, GATE_AT, approach_facing, 8.2);

    // Hero shoreline boulders anchoring the headland cliff foot.
    let boulder = kit::boulder(&mut scene);
    for (p, yaw, h) in [
        (Vec2::new(4.5, -5.0), 0.8, 2.6),
        (Vec2::new(-1.5, -14.0), 2.1, 3.1),
        (Vec2::new(-25.0, -4.0), 4.2, 2.4),
        (Vec2::new(14.0, 26.0), 1.4, 1.7),
    ] {
        let base = ground_at(p);
        boulder.place(&mut scene, base - Vec3::Y * (h * 0.3), yaw, h);
    }

    // Grounded stone brazier plinth + roaring fire particles + warm point light.
    let brazier_base = ground_at(BRAZIER_AT);
    let plinth_mat = kit::surface_tinted(&mut scene, "stone", [0.68, 0.64, 0.58]);
    let plinth_mesh = scene.add_mesh(kit::block(
        Vec3::new(-0.9, -0.5, -0.9),
        Vec3::new(0.9, 0.85, 0.9),
        1.2,
    ));
    scene.add_instance(
        plinth_mesh,
        plinth_mat,
        Mat4::from_translation(brazier_base),
    );
    let fire_origin = brazier_base + Vec3::Y * 0.85;
    let fire = campfire(&mut scene);
    logs(&mut scene, fire_origin);
    light_campfire(&mut scene, &fire, fire_origin, 100);
    scene.lighting.lights.push(LightDesc {
        kind: LightKind::Point,
        position: fire_origin + Vec3::Y * 0.9,
        color: Vec3::new(1.0, 0.52, 0.18),
        intensity: 34.0,
        range: 24.0,
        radius: 0.2,
        cast_shadows: true,
        mobility: og_render::LightMobility::Movable,
    });

    // 5. Golden-hour physical sky, volumetric clouds & sunlit valley mist.
    let sun_dir = Vec3::new(-0.78, 0.24, -0.58).normalize();
    physical_light_under(&mut scene, sun_dir);
    scene.lighting.light.max_shadow_distance = 260.0;
    let clouds = Clouds {
        low: CloudLayer {
            coverage: 0.44,
            ..CloudLayer::default()
        },
        high: CirrusLayer {
            coverage: 0.22,
            ..CirrusLayer::default()
        },
        scale: 5200.0,
        detail: 0.6,
        ..Clouds::default()
    };
    clouds.light_scene(&mut scene);
    scene.atmosphere.clouds = Some(clouds);
    scene.atmosphere.fog = Some(Fog {
        color: Vec3::new(0.95, 0.86, 0.74),
        density: 0.0014,
        start: 36.0,
        height: 4.5,
        height_density: 0.006,
        falloff: 0.12,
        anisotropy: 0.72,
        ..Default::default()
    });
    scene.atmosphere.wind = Some(Wind {
        strength: 0.22,
        direction: Vec3::new(0.85, 0.0, -0.52).normalize(),
        speed: 2.2,
        gust: 0.35,
        ..Wind::default()
    });

    // 6. Composed golden-hour camera framing foreground meadow, ruined gate,
    //    headland watchtower & brazier, sparkling coastal bay, and alpine ridge.
    let eye_xz = Vec2::new(11.0, 44.0);
    let eye_y = terrain_height(eye_xz.x, eye_xz.y) + 5.8;
    scene.frame.camera = Camera {
        position: Vec3::new(eye_xz.x, eye_y, eye_xz.y),
        target: Vec3::new(-6.0, 9.5, -24.0),
        near: 0.25,
        far: 8000.0,
        projection: Projection::Perspective {
            fov_y_degrees: 48.0,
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

/// `showcase@hud`: Sleek post-UI HUD overlay drawn cleanly after post-processing
/// (compass ribbon, vitals bars, objective badge).
pub(super) fn with_hud(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    let font = crate::stage::text::load_font(scene)?;
    let mut o = Overlay::new(1280.0, 720.0, 0.0);

    let card_bg = [0.02, 0.026, 0.036, 0.78];
    let card_border = [0.78, 0.66, 0.44, 0.45];
    let bar_track = [0.06, 0.07, 0.09, 0.9];

    let push_panel = |o: &mut Overlay, r: [f32; 4], radius: f32, layer: i32| {
        let mut fill = UiShape::rect(r, radius, card_bg);
        fill.layer = layer;
        o.ui.shapes.push(fill);
        let mut stroke = UiShape::rect(r, radius, card_border);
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

    // Top-left vitals bar (HP + Stamina).
    push_panel(&mut o, [28.0, 24.0, 296.0, 92.0], 10.0, 0);
    o.texts.push(text(
        "WARDEN",
        46.0,
        50.0,
        15.0,
        [0.95, 0.88, 0.72, 0.95],
        2,
    ));
    o.texts.push(text(
        "HP 86/100",
        232.0,
        50.0,
        14.0,
        [0.85, 0.88, 0.92, 0.85],
        2,
    ));
    let mut hp_bg = UiShape::rect([46.0, 62.0, 260.0, 14.0], 6.0, bar_track);
    hp_bg.layer = 2;
    o.ui.shapes.push(hp_bg);
    let mut hp_fill = UiShape::rect([46.0, 62.0, 224.0, 14.0], 6.0, [0.86, 0.22, 0.16, 1.0]);
    hp_fill.layer = 3;
    o.ui.shapes.push(hp_fill);

    let mut st_bg = UiShape::rect([46.0, 84.0, 260.0, 10.0], 5.0, bar_track);
    st_bg.layer = 2;
    o.ui.shapes.push(st_bg);
    let mut st_fill = UiShape::rect([46.0, 84.0, 188.0, 10.0], 5.0, [0.92, 0.68, 0.18, 1.0]);
    st_fill.layer = 3;
    o.ui.shapes.push(st_fill);

    // Top-center compass ribbon with golden headland beacon pip.
    push_panel(&mut o, [450.0, 24.0, 380.0, 42.0], 21.0, 0);
    o.texts.push(text(
        "W    ·    NW    ·    N    ·    NE    ·    E",
        482.0,
        51.0,
        15.0,
        [0.92, 0.94, 0.96, 0.9],
        2,
    ));
    let mut pip = UiShape::rect([606.0, 58.0, 10.0, 10.0], 5.0, [1.0, 0.76, 0.22, 1.0]);
    pip.paint = UiPaint::Solid([1.0, 0.76, 0.22, 1.0]);
    pip.layer = 3;
    o.ui.shapes.push(pip);

    // Top-right objective badge.
    push_panel(&mut o, [968.0, 24.0, 284.0, 72.0], 10.0, 0);
    o.sprites.push(Sprite {
        texture: None,
        position: Vec3::new(986.0, 40.0, 0.0),
        size: Vec2::new(4.0, 40.0),
        anchor: Vec2::ZERO,
        color: [0.98, 0.72, 0.24, 1.0],
        layer: 2,
        ..Default::default()
    });
    o.texts.push(text(
        "HEADLAND BEACON",
        1002.0,
        54.0,
        16.0,
        [1.0, 0.92, 0.72, 1.0],
        2,
    ));
    o.texts.push(text(
        "Reach the Watchtower (68 m)",
        1002.0,
        78.0,
        14.0,
        [0.82, 0.86, 0.92, 0.88],
        2,
    ));

    scene.ui.overlay = Some(o);
    Ok(())
}
