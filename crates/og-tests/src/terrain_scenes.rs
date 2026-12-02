//! The 2 km island's land (hills, a ridge of mountains to the north, a
//! lake, beaches into the sea: og-worldgen's generator over a shape drawn
//! here) and its four layers (grass, rock on slopes, sand by the water,
//! snow on the peaks), the fair afternoon the outdoor scenes stand in, and
//! grass tufts to scatter.

use crate::fx_scenes::{smooth, tiling_fbm};
use crate::scenes::texture;
use glam::{Vec2, Vec3};
use og_render::{
    Background, ColorSpace, DirectionalLight, Environment, Fog, MeshData, ProceduralSky,
    RenderScene, TerrainControl, TerrainData, TerrainLayer, TerrainScatter, Vertex,
};
use std::sync::{Arc, OnceLock};

/// The island's extent (m) and samples per side (a 2 m grid).
pub const ISLAND_SIZE: f32 = 2048.0;
pub const ISLAND_SAMPLES: u32 = 1025;
/// Where the lake is (its centre's xz) and its surface's height.
pub const LAKE: Vec2 = Vec2::new(180.0, 260.0);
pub const LAKE_LEVEL: f32 = 6.0;

/// The island's shape before the generator works it: the coast (land
/// inside about 0.78 of the half size, sea floor beyond), hills, a ridge
/// of mountains to the north (-z), highest towards the middle, and the
/// lake's basin below its level. og-core's noise; where it stands is the
/// scene's, which the recipe has no source for.
fn island_shape(x: f32, z: f32) -> f32 {
    let r = Vec2::new(x, z * 1.15).length() / (ISLAND_SIZE * 0.5);
    let land = 1.0 - smooth(0.62, 0.92, r);
    use og_core::noise::{Fbm, NoiseKind};
    let hills = Fbm {
        seed: 11,
        octaves: 6,
        frequency: 1.0 / 420.0,
        lacunarity: 2.03,
        ..Default::default()
    };
    let hills = hills.at_world(x as f64, z as f64) * 50.0 + 24.0;
    let north = smooth(-60.0, -520.0, z) * (1.0 - smooth(380.0, 820.0, x.abs()));
    // Ridged multifractal, each octave's crest squared: sharp ridge lines
    // over broad massifs.
    let crests: f32 = (0..5)
        .map(|o| {
            let octave = Fbm {
                seed: 23 + o,
                kind: NoiseKind::Ridged,
                octaves: 1,
                frequency: 2.1f32.powi(o as i32) / 360.0,
                ..Default::default()
            };
            let n = (octave.at_world(x as f64, z as f64) + 1.0) * 0.5;
            n * n * 0.5f32.powi(o as i32 + 1)
        })
        .sum();
    let peaks = crests * 330.0 * north;
    let h = (hills + peaks) * land - 30.0 * (1.0 - land);
    let d = (Vec2::new(x, z) - LAKE).length() / 170.0;
    let basin = 1.0 - smooth(0.55, 1.15, d);
    h * (1.0 - basin) + (LAKE_LEVEL - 9.0 + d * d * 6.0) * basin
}

/// The track from the lake's south shore towards the south coast.
fn island_track() -> Vec<Vec2> {
    (0..=10)
        .map(|i| {
            let z = LAKE.y + 90.0 + i as f32 * 50.0;
            Vec2::new(
                LAKE.x - 40.0 + (z - LAKE.y) * 0.25 + (z * 0.01).sin() * 30.0,
                z,
            )
        })
        .collect()
}

/// The island's recipe over [`island_shape`]: fluvial and thermal erosion,
/// the track laid into the ground, and the layers painted by the ground:
/// grass on the gentle land, rock on slopes, sand on the beaches, the
/// lake's shore and the track, snow on the peaks.
fn island_desc() -> og_api::wire::TerrainDesc {
    use og_api::wire::{
        CorridorPart, CorridorSection, FluvialErosionDesc, MaterialBand, MaterialInput,
        MaterialRuleDesc, MaterialsDesc, RoadsDesc, TerrainDesc, TerrainStage, ThermalErosionDesc,
    };
    let band = |input, min, max, fade, breakup| MaterialBand {
        input,
        min,
        max,
        fade,
        breakup,
    };
    let rule = |layer, bands| MaterialRuleDesc {
        layer,
        bands,
        ..Default::default()
    };
    let (height, slope) = (MaterialInput::Height, MaterialInput::Slope);
    let (low, high) = (-1.0e6, 1.0e6);
    let beach = LAKE_LEVEL + 2.5;
    TerrainDesc {
        size: Vec2::splat(ISLAND_SIZE),
        columns: ISLAND_SAMPLES,
        rows: ISLAND_SAMPLES,
        seed: 11,
        sea: Some(0.0),
        noise: None,
        detail: None,
        stages: vec![
            TerrainStage::Erosion(FluvialErosionDesc {
                steps: 100,
                erosion: 3.0e-3,
                deposition: 0.5,
                diffusion: 0.1,
                ..Default::default()
            }),
            TerrainStage::Thermal(ThermalErosionDesc {
                talus: 45.0,
                iterations: 30,
                ..Default::default()
            }),
            TerrainStage::Roads(RoadsDesc {
                paths: vec![island_track()],
                section: CorridorSection {
                    parts: [("deck", 4.5), ("shoulder", 1.5)]
                        .map(|(name, width)| CorridorPart {
                            name: name.into(),
                            width,
                            layer: Some(2),
                            ..Default::default()
                        })
                        .to_vec(),
                    clearance: 0.2,
                    reach: 6.0,
                    ..Default::default()
                },
                smooth: 60.0,
                ..Default::default()
            }),
            TerrainStage::Materials(MaterialsDesc {
                rules: vec![
                    rule(
                        0,
                        vec![
                            band(height, beach + 2.5, 185.0, 2.5, 1.5),
                            band(slope, 0.0, 34.0, 6.0, 4.0),
                        ],
                    ),
                    rule(1, vec![band(slope, 30.0, 90.0, 6.0, 4.0)]),
                    rule(
                        2,
                        vec![
                            band(height, low, beach, 2.5, 1.5),
                            band(slope, 0.0, 32.0, 6.0, 0.0),
                        ],
                    ),
                    rule(
                        3,
                        vec![
                            band(height, 175.0, high, 25.0, 20.0),
                            band(slope, 0.0, 40.0, 8.0, 0.0),
                        ],
                    ),
                ],
                ..Default::default()
            }),
        ],
    }
}

/// The island as the recipe made it (once per process).
pub(crate) fn island_generated() -> &'static og_worldgen::terrain::Generated {
    static DONE: OnceLock<og_worldgen::terrain::Generated> = OnceLock::new();
    DONE.get_or_init(|| {
        let n = ISLAND_SAMPLES;
        let cell = ISLAND_SIZE / (n - 1) as f32;
        let shape = (0..n * n)
            .map(|i| {
                let (c, r) = ((i % n) as f32, (i / n) as f32);
                island_shape(-ISLAND_SIZE * 0.5 + c * cell, -ISLAND_SIZE * 0.5 + r * cell)
            })
            .collect();
        og_generation::terrain_recipe(&island_desc(), Some(shape), None)
            .and_then(|r| r.run(&mut og_worldgen::graph::NoStore, &mut |_, _| {}))
            .expect("the island's recipe")
    })
}

/// The island's height at world xz (the terrain is centred on the
/// origin), between its generated samples.
pub fn island_height(x: f32, z: f32) -> f32 {
    let n = ISLAND_SAMPLES as usize;
    let h = &island_generated().heights;
    let at = |v: f32| {
        let f = ((v / ISLAND_SIZE + 0.5) * (n - 1) as f32).clamp(0.0, (n - 1) as f32 - 1e-3);
        (f as usize, f.fract())
    };
    let ((c, fx), (r, fz)) = (at(x), at(z));
    let s = |c: usize, r: usize| h[r * n + c];
    let top = s(c, r) + (s(c + 1, r) - s(c, r)) * fx;
    let bottom = s(c, r + 1) + (s(c + 1, r + 1) - s(c, r + 1)) * fx;
    top + (bottom - top) * fz
}

/// The island's height field and its control map, as generated.
pub fn island() -> TerrainData {
    let g = island_generated();
    TerrainData {
        size: Vec2::splat(ISLAND_SIZE),
        columns: ISLAND_SAMPLES,
        rows: ISLAND_SAMPLES,
        heights: Arc::from(g.heights.as_slice()),
        control: g.control.as_ref().map(|rgba| TerrainControl {
            width: ISLAND_SAMPLES,
            height: ISLAND_SAMPLES,
            rgba: Arc::from(rgba.as_slice()),
        }),
        holes: None,
    }
}

/// The island's four layers (where each shows is the recipe's control
/// map), their textures made here.
pub fn island_layers(scene: &mut RenderScene) -> Vec<TerrainLayer> {
    let grass = scene.add_texture(texture(256, ColorSpace::Srgb, |u, v| {
        let blades = tiling_fbm(u, v, 32, 5);
        let patches = tiling_fbm(u, v, 4, 7);
        let g = 0.65 + 0.5 * blades;
        let c = [
            (58.0 + 30.0 * patches) * g,
            (92.0 + 26.0 * patches) * g,
            (36.0 + 8.0 * patches) * g,
        ];
        // Alpha: the layer's height (tufts stand out over sand).
        [
            c[0] as u8,
            c[1] as u8,
            c[2] as u8,
            (120.0 + 120.0 * blades) as u8,
        ]
    }));
    let rock = scene.add_texture(texture(256, ColorSpace::Srgb, |u, v| {
        let strata = (v * 40.0 + tiling_fbm(u, v, 8, 3) * 6.0).sin() * 0.5 + 0.5;
        let grain = tiling_fbm(u, v, 32, 9);
        let g = 0.55 + 0.35 * grain + 0.15 * strata;
        [
            (118.0 * g) as u8,
            (110.0 * g) as u8,
            (102.0 * g) as u8,
            (90.0 + 160.0 * grain) as u8,
        ]
    }));
    let rock_normal = scene.add_texture(texture(256, ColorSpace::Linear, |u, v| {
        let e = 1.0 / 256.0;
        let h = |u: f32, v: f32| tiling_fbm(u, v, 16, 21) + 0.4 * tiling_fbm(u, v, 64, 22);
        let dx = (h(u + e, v) - h(u - e, v)) * 18.0;
        let dy = (h(u, v + e) - h(u, v - e)) * 18.0;
        let n = Vec3::new(-dx, -dy, 1.0).normalize();
        [
            ((n.x * 0.5 + 0.5) * 255.0) as u8,
            ((n.y * 0.5 + 0.5) * 255.0) as u8,
            ((n.z * 0.5 + 0.5) * 255.0) as u8,
            255,
        ]
    }));
    let sand = scene.add_texture(texture(256, ColorSpace::Srgb, |u, v| {
        let ripples = ((u + tiling_fbm(u, v, 4, 31) * 0.2) * 48.0 * std::f32::consts::TAU).sin();
        let g = 0.88 + 0.06 * ripples + 0.1 * tiling_fbm(u, v, 64, 33);
        [(196.0 * g) as u8, (178.0 * g) as u8, (136.0 * g) as u8, 60]
    }));
    let snow = scene.add_texture(texture(256, ColorSpace::Srgb, |u, v| {
        let g = 0.92 + 0.08 * tiling_fbm(u, v, 16, 41);
        [(236.0 * g) as u8, (240.0 * g) as u8, (248.0 * g) as u8, 200]
    }));
    vec![
        TerrainLayer {
            albedo: Some(grass),
            color: Vec3::ONE,
            roughness: 0.95,
            tile: 6.0,
            anti_tiling: 1.0,
            macro_variation: 0.6,
            height_contrast: 0.4,
            ..Default::default()
        },
        TerrainLayer {
            albedo: Some(rock),
            normal: Some(rock_normal),
            color: Vec3::ONE,
            roughness: 0.85,
            tile: 14.0,
            triplanar: true,
            anti_tiling: 0.5,
            macro_variation: 0.4,
            ..Default::default()
        },
        TerrainLayer {
            albedo: Some(sand),
            color: Vec3::ONE,
            roughness: 0.9,
            tile: 5.0,
            anti_tiling: 1.0,
            macro_variation: 0.4,
            ..Default::default()
        },
        TerrainLayer {
            albedo: Some(snow),
            color: Vec3::ONE,
            roughness: 0.6,
            tile: 8.0,
            height_contrast: 0.6,
            anti_tiling: 1.0,
            ..Default::default()
        },
    ]
}

/// The physical sky over the scene's sun, left where it stands: its light
/// and the sky's the colours Earth's air gives the sun at `hours` (6 at
/// the horizon, 15° higher each hour), the scene's haze in the horizon's
/// colour, and fair-weather cumulus with their shadows on the land. The
/// sky is drawn per pixel, which the clouds need.
pub fn fair_sky(scene: &mut RenderScene, hours: f32) {
    let sun = scene.lighting.light.direction_to_light;
    // A path with no tilt: only the look's colours are taken.
    let look = og_render::day_night(hours, 0.0, 57.3)
        .with_atmosphere(&og_render::PhysicalAtmosphere::EARTH);
    let key = look.key();
    scene.lighting.light.color = key.color;
    scene.lighting.light.intensity = key.intensity;
    scene.lighting.environment = Environment {
        sky: ProceduralSky {
            sun_direction: sun,
            sun_color: look.sun_color,
            look: Some(look.sky),
        },
        intensity: look.ambient,
        background: Background::Procedural {
            sun_direction: sun,
            sun_color: look.sun_color,
        },
        ..Environment::default()
    };
    scene.atmosphere.adaptation = look.adaptation;
    if let Some(fog) = &mut scene.atmosphere.fog {
        fog.color = look.fog_color;
        fog.sun_color = look.fog_sun.unwrap_or(fog.sun_color);
    }
    let clouds = og_render::Clouds {
        low: og_render::CloudLayer {
            coverage: 0.4,
            ..og_render::CloudLayer::default()
        },
        high: og_render::CirrusLayer {
            coverage: 0.15,
            ..og_render::CirrusLayer::default()
        },
        scale: 6000.0,
        detail: 0.55,
        ..og_render::Clouds::default()
    };
    clouds.light_scene(scene);
    scene.atmosphere.clouds = Some(clouds);
    // Their shapes some minutes into the wind's drift.
    scene.frame.tick = 9000;
}

/// The island's afternoon: the sun, the sky lighting the scene and a
/// light haze.
pub fn afternoon(scene: &mut RenderScene) {
    let sun = Vec3::new(0.62, 0.45, 0.4);
    scene.lighting.light = DirectionalLight {
        direction_to_light: sun,
        color: Vec3::new(1.0, 0.93, 0.82),
        intensity: 3.2,
        max_shadow_distance: 400.0,
        ..Default::default()
    };
    scene.lighting.environment = Environment {
        sky: ProceduralSky {
            sun_direction: sun,
            sun_color: Vec3::new(1.0, 0.9, 0.76),
            look: None,
        },
        intensity: 0.7,
        background: Background::Sky,
        ..Environment::default()
    };
    scene.atmosphere.fog = Some(Fog {
        color: Vec3::new(0.62, 0.7, 0.8),
        density: 0.00018,
        start: 150.0,
        height_density: 0.0006,
        height: 0.0,
        falloff: 0.01,
        sky: 0.2,
        ..Default::default()
    });
}

/// A clump of fourteen grass blades up to 0.55 m tall, their roots spread
/// over a disc 0.2 m in radius (so neighbouring clumps close into turf):
/// each a thin strip of two quads and a tip, curving outwards as it rises,
/// drawn on both sides, dark at the root and lighter to the tip, one in
/// three a drier tone, its normals leaning up so the clump shades like the
/// meadow under it.
pub fn grass_tuft() -> MeshData {
    const BLADES: u32 = 14;
    let mut m = MeshData::default();
    for b in 0..BLADES {
        let yaw = b as f32 * 2.4 + 0.3;
        let (s, c) = yaw.sin_cos();
        let out = Vec3::new(c, 0.0, s);
        let side = Vec3::new(-s, 0.0, c);
        let root = out * (0.2 * ((b as f32 + 0.5) / BLADES as f32).sqrt());
        let tall = 0.34 + 0.07 * (b % 4) as f32;
        let reach = 0.1 + 0.035 * (b % 3) as f32;
        let tone = [[0.86, 1.0, 0.7], [0.78, 0.92, 0.62], [1.0, 0.96, 0.52]][(b % 3) as usize];
        let n = (Vec3::Y * 2.0 + out).normalize();
        // The blade's middle line and its half width at `t` of its height.
        let at = |t: f32| root + out * (reach * t * t) + Vec3::Y * (tall * t);
        let half = |t: f32| side * (0.028 * (1.0 - 0.75 * t));
        for face in [1.0f32, -1.0] {
            let first = m.vertices.len() as u32;
            for (p, u, v, shade) in [
                (at(0.0) - half(0.0), 0.0, 0.0, 0.4),
                (at(0.0) + half(0.0), 1.0, 0.0, 0.4),
                (at(0.55) - half(0.55), 0.0, 0.55, 0.78),
                (at(0.55) + half(0.55), 1.0, 0.55, 0.78),
                (at(1.0), 0.5, 1.0, 1.0),
            ] {
                m.vertices.push(Vertex {
                    position: p.into(),
                    normal: (n * face.max(0.6)).normalize().into(),
                    uv: [u, v],
                    color: [shade * tone[0], shade * tone[1], shade * tone[2], 1.0],
                    tangent: [0.0; 4],
                });
            }
            for [i, j, k] in [[0, 2, 1], [1, 2, 3], [2, 4, 3]] {
                if face > 0.0 {
                    m.indices.extend([first + i, first + j, first + k]);
                } else {
                    m.indices.extend([first + i, first + k, first + j]);
                }
            }
        }
    }
    m
}

/// The grass scene's grass: layer 0 (grass).
pub fn grass_scatter() -> TerrainScatter {
    TerrainScatter {
        layer: 0,
        density: 6.0,
        distance: 60.0,
        fade: 0.35,
        scale: [0.8, 1.4],
        align: 0.3,
        seed: 3,
        sway: 1.0,
        ..Default::default()
    }
}
