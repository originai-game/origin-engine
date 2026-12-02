//! The 2 km island (`crate::stage::island`'s land and layers) dressed as a
//! meadow under a fair afternoon, and the views of it: from 150 m over a
//! valley (`terrain-mid`, with `@tiling` looking down on the gate), from
//! 700 m out at sea (`terrain-far`), and at eye height in its grass
//! (`terrain-grass`).

use super::holes::{PIT_X, PIT_Z};
use crate::registry::GfxScene;
use crate::stage::island::{
    ISLAND_SAMPLES, ISLAND_SIZE, LAKE, LAKE_LEVEL, grass_scatter, grass_tuft, island,
    island_generated, island_height, island_layers,
};
use crate::stage::kit;
use crate::stage::light::{afternoon, fair_sky};
use crate::stage::ruins::ruined_gate;
use crate::stage::textures::hash2;
use glam::{Vec2, Vec3};
use og_render::{Camera, Material, Projection, RenderScene, ScatterDraw, Terrain, WaterBody};

/// The island's terrain with its layers, alone in an empty scene.
pub(crate) fn island_terrain() -> RenderScene {
    let mut scene = RenderScene::new();
    let data = island();
    let handle = scene.add_terrain(data);
    let layers = island_layers(&mut scene);
    scene.world.terrains.push(Terrain {
        layers,
        height_blend: 0.6,
        ..Terrain::new(handle)
    });
    scene
}

/// Where the near camera stands on the meadow (xz) and the way it looks
/// (a unit bearing in xz): what [`meadow_set`] is laid out from.
pub(crate) const MEADOW_EYE: Vec2 = Vec2::new(-80.0, 150.0);
pub(crate) const MEADOW_AHEAD: Vec2 = Vec2::new(-0.316_228, -0.948_683);

/// The meadow's boulders (xz): shadow casters at the near camera.
const MEADOW_BOULDERS: [(f32, f32); 4] = [
    (-96.0, 120.0),
    (-104.0, 128.0),
    (-88.0, 133.0),
    (-110.0, 112.0),
];

/// The meadow's set (the kit's models, `crate::stage::kit`), laid out for the
/// near camera and standing for every other view of the island: the
/// boulders in front of it, a ruined gate with its columns across the way
/// to the mountains, a watchtower on the rise behind the gate, and stands
/// of pines either side of the view and up to the mountains' foot.
fn meadow_set(scene: &mut RenderScene) {
    let ground = |p: Vec2| Vec3::new(p.x, island_height(p.x, p.y), p.y);
    // `ahead` metres along the near camera's view, `right` metres to its right.
    let right = Vec2::new(-MEADOW_AHEAD.y, MEADOW_AHEAD.x);
    let at = |ahead: f32, to_right: f32| MEADOW_EYE + MEADOW_AHEAD * ahead + right * to_right;
    let turn = |i: u32| hash2(i as i32, 7, 0x3ead) * std::f32::consts::TAU;
    let facing = MEADOW_AHEAD.x.atan2(MEADOW_AHEAD.y);

    let boulder = kit::boulder(scene);
    for (i, &(x, z)) in MEADOW_BOULDERS.iter().enumerate() {
        let r = 1.2 + i as f32 * 0.5;
        let foot = ground(Vec2::new(x, z)) - Vec3::Y * 0.3 * r;
        boulder.place(scene, foot, turn(i as u32), r * 1.7);
    }
    // Smaller stones about the gate and the tower's rise.
    for (i, (ahead, to_right, h)) in [
        (52.0, 30.0, 1.3),
        (70.0, -8.0, 1.0),
        (96.0, 22.0, 1.8),
        (128.0, 52.0, 2.4),
        (24.0, 17.0, 0.9),
    ]
    .into_iter()
    .enumerate()
    {
        let foot = ground(at(ahead, to_right)) - Vec3::Y * 0.25 * h;
        boulder.place(scene, foot, turn(i as u32 + 10), h);
    }

    // The gate across the way to the mountains.
    ruined_gate(scene, ground, at(62.0, 13.0), facing, 9.5);

    // The watchtower on the highest ground near the rise behind the gate.
    let rise = {
        let c = at(150.0, 44.0);
        let mut best = c;
        for dz in -8..=8 {
            for dx in -8..=8 {
                let p = c + Vec2::new(dx as f32, dz as f32) * 4.0;
                if island_height(p.x, p.y) > island_height(best.x, best.y) {
                    best = p;
                }
            }
        }
        best
    };
    let tower = kit::prop(scene, "watchtower");
    tower.place(scene, ground(rise) - Vec3::Y * 0.4, 2.2, 22.0);

    // The pines: one by the boulders, then woods placed by rules on ground
    // neither shore nor steep, gathered into stands, keeping clear of the
    // near camera's view to the mountains, the tower's rise and the pit.
    let pine = kit::prop(scene, "pine");
    pine.place(scene, ground(at(36.0, -21.0)), turn(30), 15.0);
    let view = [at(-10.0, 0.0), at(420.0, 0.0)].map(|p| [f64::from(p.x), f64::from(p.y)]);
    for p in island_pines(&view, rise) {
        pine.place(
            scene,
            Vec3::new(p.at[0] as f32, p.at[1] as f32 - 0.3, p.at[2] as f32),
            2.0 * p.rotation[1].atan2(p.rotation[3]),
            15.5 * p.scale[1],
        );
    }
}

/// The island's pines: og-worldgen's place stage over the generated
/// heights, in the world frame (the terrain centred on the origin).
fn island_pines(view: &[[f64; 2]; 2], rise: Vec2) -> Vec<og_worldgen::place::Placed> {
    use og_worldgen::place::{self, Band, Cluster, Exclusion, Ground, Layer};
    use og_worldgen::{Field, Lattice, Region};
    let n = ISLAND_SAMPLES;
    let half = f64::from(ISLAND_SIZE) * 0.5;
    let lattice = Lattice {
        spacing: [f64::from(ISLAND_SIZE / (n - 1) as f32); 2],
    };
    let region = Region {
        start: [0, 0],
        size: [n, n],
        halo: 0,
    };
    let height = Field {
        region,
        data: island_generated().heights.clone(),
    };
    let slope = og_worldgen::analyse::slope(&lattice, &height);
    let density = place::density(
        region,
        &[
            (
                &height,
                Band {
                    min: LAKE_LEVEL + 4.0,
                    max: 170.0,
                    fade: 2.0,
                },
            ),
            (
                &slope,
                Band {
                    min: 0.0,
                    max: 30.0,
                    fade: 6.0,
                },
            ),
        ],
    )
    .expect("the pines' density");
    let shift = |[x, z]: [f64; 2]| [x + half, z + half];
    let layer = Layer {
        seed: 0x91e0,
        density: Some(0),
        radius: [7.0, 7.0],
        rounds: 4,
        cluster: Some(Cluster {
            scale: 70.0,
            threshold: 0.58,
        }),
        exclude: vec![
            Exclusion::Path {
                points: view.iter().copied().map(shift).collect(),
                width: 70.0,
            },
            Exclusion::Circle {
                centre: shift([f64::from(rise.x), f64::from(rise.y)]),
                radius: 9.0,
            },
            // The pit the holes scenes cut and wall (`PIT_X`, `PIT_Z`).
            Exclusion::Circle {
                centre: shift([
                    f64::from(PIT_X[0] + PIT_X[1]) * 0.5,
                    f64::from(PIT_Z[0] + PIT_Z[1]) * 0.5,
                ]),
                radius: 16.0,
            },
        ],
        scale: [0.6, 1.0],
        ..Default::default()
    };
    let ground = Ground {
        lattice,
        region,
        height: Some(&height),
        fields: &[&density],
    };
    let mut pines = place::place(&ground, &[layer]).expect("the island's pines");
    for p in &mut pines {
        p.at[0] -= half;
        p.at[2] -= half;
    }
    pines
}

/// The island with its meadow's set ([`meadow_set`]) on a fair afternoon
/// ([`fair_afternoon`]). Its grass and rock layers are the kit's (colour
/// and normal map), so the ground holds up at eye height.
pub(crate) fn island_meadow() -> RenderScene {
    let mut scene = island_terrain();
    let (color, normal) = kit::layer_maps(&mut scene, "grass");
    let grass = &mut scene.world.terrains[0].layers[0];
    grass.albedo = Some(color);
    grass.normal = Some(normal);
    grass.tile = 3.5;
    grass.anti_tiling = 0.5;
    let (color, normal) = kit::layer_maps(&mut scene, "rock");
    let rock = &mut scene.world.terrains[0].layers[1];
    rock.albedo = Some(color);
    rock.normal = Some(normal);
    rock.tile = 18.0;
    meadow_set(&mut scene);
    fair_afternoon(&mut scene);
    scene
}

/// [`afternoon`] under the physical sky: the same sun (so every shadow
/// falls where it did) 31° up, as [`fair_sky`] colours it.
pub(crate) fn fair_afternoon(scene: &mut RenderScene) {
    afternoon(scene);
    fair_sky(scene, 8.07);
}

/// A camera at `position` looking at `target` with the island's frustum
/// (0.3 m to 12 km, 55° high).
pub(crate) fn camera_at(position: Vec3, target: Vec3) -> Camera {
    Camera {
        position,
        target,
        near: 0.3,
        far: 12000.0,
        projection: Projection::Perspective {
            fov_y_degrees: 55.0,
        },
        ..Default::default()
    }
}

/// Where the island is seen from.
#[derive(Clone, Copy)]
pub(crate) enum View {
    /// On the meadow at eye height, looking at the boulders and the
    /// mountains.
    Near,
    /// From 150 m over a valley.
    Mid,
    /// From 700 m up out at sea, across the whole island.
    Far,
}

/// The island's meadow seen from `view`, the sea round it out to the
/// horizon breaking on its beaches, its lake in its basin.
pub(crate) fn island_view(view: View) -> RenderScene {
    let mut scene = island_meadow();
    let ground = |x: f32, z: f32| island_height(x, z);
    scene.frame.camera = match view {
        View::Near => {
            let (x, z) = (MEADOW_EYE.x, MEADOW_EYE.y);
            camera_at(
                Vec3::new(x, ground(x, z) + 1.8, z),
                Vec3::new(-110.0, ground(-110.0, 60.0) + 10.0, 60.0),
            )
        }
        View::Mid => {
            let (x, z) = (-260.0, 260.0);
            camera_at(
                Vec3::new(x, ground(x, z) + 150.0, z),
                Vec3::new(0.0, 60.0, -220.0),
            )
        }
        // From 700 m up the horizon is 95 km off: the view and the sea
        // reach well past it, so the sea meets the sky in one line.
        View::Far => Camera {
            far: 1.0e6,
            ..camera_at(
                Vec3::new(240.0, 700.0, 1350.0),
                Vec3::new(0.0, 40.0, -150.0),
            )
        },
    };
    scene.world.water.push(island_sea());
    scene.world.water.push(island_lake());
    scene
}

/// The sea round the island as og.TerrainWater makes it (og.Sea's
/// defaults, the island's terrain as its seabed: the waves shoal and break
/// on its beaches) under a 6 m/s breeze from the south-west: og.Sea's one
/// parameter here, as a calm sea has no waves.
fn island_sea() -> WaterBody {
    use crate::review::water::forms;
    let n = ISLAND_SAMPLES;
    let cell = ISLAND_SIZE / (n - 1) as f32;
    let depth: Vec<f32> = island_generated().heights.iter().map(|h| -h).collect();
    let shore = og_env::ocean::Shore::new(Vec2::splat(-ISLAND_SIZE * 0.5), cell, n, n, &depth)
        .expect("the island's seabed");
    forms::with_shore(forms::sea(forms::wind_sea(Vec2::new(4.2, -4.2))), shore)
}

/// The island's lake (og.Lake, its basin's 360 m square at its level; the
/// land above the level hides the rest), at og.Water's and og.Lake's
/// defaults: the lake medium, its waves the wind's.
pub(crate) fn island_lake() -> WaterBody {
    crate::review::water::forms::lake(Vec3::new(LAKE.x, LAKE_LEVEL, LAKE.y), Vec2::splat(360.0))
}

/// `terrain-mid`: the terrain's clipmap rings and its shadows at mid
/// distance. From 150 m over a valley of the island towards the mountains:
/// several of the clipmap's levels in one view with no seam between them,
/// the meadow's grass and the rock on the slopes, the snow on the peaks,
/// the ruined gate, the watchtower and the woods casting into the
/// cascades, the sea beyond.
pub fn mid(g: &mut GfxScene) -> Result<(), String> {
    g.scene = island_view(View::Mid);
    Ok(())
}

/// `terrain-mid@tiling`: the meadow round the ruined gate from 36 m above,
/// as a strategy game looks down on its map: the layers' textures turned
/// and moved in hexagons (`TerrainLayer.anti_tiling`), so no 3.5 m period
/// of the grass, nor the rock's, shows across the ground.
pub fn tiling(g: &mut GfxScene) -> Result<(), String> {
    let right = Vec2::new(-MEADOW_AHEAD.y, MEADOW_AHEAD.x);
    let gate = MEADOW_EYE + MEADOW_AHEAD * 62.0 + right * 13.0;
    let eye = MEADOW_EYE + MEADOW_AHEAD * 20.0 + right * 20.0;
    g.scene.frame.camera = Camera {
        projection: Projection::Perspective {
            fov_y_degrees: 42.0,
        },
        ..camera_at(
            Vec3::new(eye.x, island_height(eye.x, eye.y) + 36.0, eye.y),
            Vec3::new(gate.x, island_height(gate.x, gate.y), gate.y),
        )
    };
    Ok(())
}

/// `terrain-far`: the clipmap's farthest rings and the sea to the
/// horizon. From 700 m up out at sea, the whole island: its coast and
/// beaches, the lake, the ridge of mountains to the north, the sea meeting
/// the sky in one line 95 km off.
pub fn far(g: &mut GfxScene) -> Result<(), String> {
    g.scene = island_view(View::Far);
    Ok(())
}

/// `terrain-grass`: grass meshes the renderer places on the terrain
/// (`ScatterDraw` on the grass layer: 14-blade tufts, 6 a square metre
/// within 60 m, fading out over the last third, casting shadows), bending in
/// og.Wind (`TerrainScatter.sway`). On the meadow at eye height towards the
/// boulders and the mountains, a gusting wind across it (0.4, gust 0.7,
/// along +x) 1.5 s in: the tufts lean downwind, further where a gust
/// passes, the boulders' shadows on them. At the compatibility tier the
/// clipmap and the scatter take their data-texture fallbacks.
pub fn grass(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = island_view(View::Near);
    let tuft = scene.add_mesh(grass_tuft());
    let blades = scene.add_material(Material {
        base_color: [0.24, 0.42, 0.1, 1.0],
        roughness: 0.85,
        ..Default::default()
    });
    scene.world.scatters.push(ScatterDraw {
        id: 0,
        terrain: 0,
        mesh: tuft,
        material: blades,
        lod_materials: [None; 2],
        instances: None,
        scatter: grass_scatter(),
        impostor: None,
        with: None,
        lods: [None; 2],
    });
    scene.atmosphere.wind = Some(og_render::Wind {
        strength: 0.4,
        direction: Vec3::new(1.0, 0.0, 0.4),
        speed: 3.0,
        gust: 0.7,
        ..og_render::Wind::default()
    });
    // The wind's phase: 1.5 s in.
    scene.frame.tick = 90;
    g.scene = scene;
    Ok(())
}
