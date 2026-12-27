//! The 2 km island ([`super::island`]'s terrain) dressed as a meadow under
//! a fair afternoon, its woods the cook's oaks and pines grown over its
//! woodland layer, and the views of it: from 150 m over a valley
//! (`terrain-mid`, with `@tiling` looking down on the gate), from 700 m
//! out at sea (`terrain-far`), and at eye height in its grass
//! (`terrain-grass`). Native only: the cook grows the trees as the scene
//! is built.

use super::holes::{PIT_X, PIT_Z};
use super::island::{camera_at, fair_afternoon, island_lake, island_terrain};
use crate::registry::GfxScene;
use crate::stage::island::{
    ISLAND_SAMPLES, ISLAND_SIZE, WOODLAND, grass_scatter, grass_tuft, island_generated,
    island_height,
};
use crate::stage::kit;
use crate::stage::plants::{bundle, model_cover, plant};
use crate::stage::ruins::ruined_gate;
use crate::stage::textures::{hash2, smooth};
use glam::{Mat4, Vec2, Vec3};
use og_cook::runtime::Bundle;
use og_render::{
    Camera, Material, Projection, RenderScene, ScatterDraw, TerrainControl, TerrainScatter,
    WaterBody,
};
use std::sync::Arc;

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

/// The point `ahead` metres along the near camera's view and `to_right`
/// metres to its right (xz).
fn along(ahead: f32, to_right: f32) -> Vec2 {
    let right = Vec2::new(-MEADOW_AHEAD.y, MEADOW_AHEAD.x);
    MEADOW_EYE + MEADOW_AHEAD * ahead + right * to_right
}

/// The highest ground near the rise behind the gate (xz), where the
/// watchtower stands.
fn rise() -> Vec2 {
    let c = along(150.0, 44.0);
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
}

/// The meadow's set (the kit's models, `crate::stage::kit`), laid out for the
/// near camera and standing for every other view of the island: the
/// boulders in front of it, a pine (an og.Model of the cook's) by them, a
/// ruined gate with its columns across the way to the mountains and a
/// watchtower on the rise behind the gate.
fn meadow_set(scene: &mut RenderScene, bundle: &Bundle) -> Result<(), String> {
    let ground = |p: Vec2| Vec3::new(p.x, island_height(p.x, p.y), p.y);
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
        let foot = ground(along(ahead, to_right)) - Vec3::Y * 0.25 * h;
        boulder.place(scene, foot, turn(i as u32 + 10), h);
    }

    // The gate across the way to the mountains.
    ruined_gate(scene, ground, along(62.0, 13.0), facing, 9.5);

    let tower = kit::prop(scene, "watchtower");
    tower.place(scene, ground(rise()) - Vec3::Y * 0.4, 2.2, 22.0);

    // The pine by the boulders, standing still as an og.Model does.
    let at = Mat4::from_translation(ground(along(36.0, -21.0))) * Mat4::from_rotation_y(turn(30));
    plant(scene, bundle, "pine")?.place(scene, at, 0.0);
    Ok(())
}

/// Gives the woods' floor back to the grass where the meadow keeps clear
/// of trees, as a level's painter would on its control map: the near
/// camera's view to the mountains (70 m wide, out to 420 m), the tower's
/// rise and the pit the holes scenes cut, each easing back into the woods
/// over 10 m.
fn clearings(scene: &mut RenderScene) {
    let handle = scene.world.terrains[0].terrain;
    let mut data = scene.terrain(handle).expect("the island").clone();
    let control = data.control.as_ref().expect("the island's control map");
    let (w, h) = (control.width, control.height);
    let page = (w * h * 4) as usize;
    let mut rgba = control.rgba.to_vec();
    let (from, to) = (along(-10.0, 0.0), along(420.0, 0.0));
    let rise = rise();
    let pit = Vec2::new(PIT_X[0] + PIT_X[1], PIT_Z[0] + PIT_Z[1]) * 0.5;
    for y in 0..h {
        for x in 0..w {
            let p = (Vec2::new(x as f32, y as f32) + 0.5) / Vec2::new(w as f32, h as f32)
                * ISLAND_SIZE
                - ISLAND_SIZE * 0.5;
            let t = ((p - from).dot(to - from) / (to - from).length_squared()).clamp(0.0, 1.0);
            let view = (p - (from + (to - from) * t)).length();
            let clear = [
                (view, 35.0),
                ((p - rise).length(), 14.0),
                ((p - pit).length(), 18.0),
            ]
            .into_iter()
            .map(|(d, r)| 1.0 - smooth(r, r + 10.0, d))
            .fold(0.0f32, f32::max);
            let at = (y * w + x) as usize * 4;
            let wood = &mut rgba[page * (WOODLAND / 4) + at + WOODLAND % 4];
            let moved = (f32::from(*wood) * clear).round() as u8;
            *wood -= moved;
            rgba[at] = rgba[at].saturating_add(moved);
        }
    }
    data.control = Some(TerrainControl {
        width: w,
        height: h,
        rgba: Arc::from(rgba),
        tracks: false,
    });
    assert!(scene.set_terrain(handle, data));
}

/// The island's woods: the cook's oaks and pines (with their impostors)
/// grown over its woodland layer as og.GroundCover with og.CoverModel
/// does, at the cover's defaults ([`model_cover`]: the pines' 0.02 a square
/// metre, about 6 m apart, closes their crowns) but for what the woods
/// are: the layer they grow on, the oaks' wider spacing for their 12 m
/// crowns (0.0036 a square metre, about 14 m apart), and the oaks placed
/// first with their crowns' footprint (6 m) kept clear of pines.
fn woods(scene: &mut RenderScene, bundle: &Bundle) -> Result<(), String> {
    let pine = model_cover().density;
    for (name, density, priority, footprint) in [("oak", 0.0036, 1, 6.0), ("pine", pine, 0, 0.0)] {
        let scatter = TerrainScatter {
            layers: 1 << WOODLAND,
            density,
            priority,
            footprint,
            ..model_cover()
        };
        plant(scene, bundle, name)?.cover(scene, name, 0, scatter)?;
    }
    Ok(())
}

/// The island with its meadow's set ([`meadow_set`]) and woods ([`woods`])
/// on a fair afternoon ([`fair_afternoon`]). Its grass and rock layers are
/// the kit's (colour and normal map), so the ground holds up at eye height.
pub(crate) fn island_meadow() -> Result<RenderScene, String> {
    let bundle = bundle()?;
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
    meadow_set(&mut scene, &bundle)?;
    clearings(&mut scene);
    woods(&mut scene, &bundle)?;
    fair_afternoon(&mut scene);
    Ok(scene)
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
pub(crate) fn island_view(view: View) -> Result<RenderScene, String> {
    let mut scene = island_meadow()?;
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
    Ok(scene)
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

/// `terrain-mid`: the terrain's clipmap rings and its shadows at mid
/// distance. From 150 m over a valley of the island towards the mountains:
/// several of the clipmap's levels in one view with no seam between them,
/// the meadow's grass and the rock on the slopes, the snow on the peaks,
/// the ruined gate, the watchtower and the woods casting into the
/// cascades, the woods handing over from their trees to their cards and
/// then to the canopy on the ground, the sea beyond.
pub fn mid(g: &mut GfxScene) -> Result<(), String> {
    g.scene = island_view(View::Mid)?;
    Ok(())
}

/// `terrain-mid@tiling`: the meadow round the ruined gate from 36 m above,
/// as a strategy game looks down on its map: the layers' textures turned
/// and moved in hexagons (`TerrainLayer.anti_tiling`), so no 3.5 m period
/// of the grass, nor the rock's, shows across the ground.
pub fn tiling(g: &mut GfxScene) -> Result<(), String> {
    let gate = along(62.0, 13.0);
    let eye = along(20.0, 20.0);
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
/// beaches, the lake, the ridge of mountains to the north, its woods a
/// canopy over the ground in stands, the sea meeting the sky in one line
/// 95 km off.
pub fn far(g: &mut GfxScene) -> Result<(), String> {
    g.scene = island_view(View::Far)?;
    Ok(())
}

/// `terrain-grass`: grass meshes the renderer places on the terrain
/// (`ScatterDraw` on the grass layer: 14-blade tufts, 6 a square metre,
/// as far as their size on screen carries them), bending in og.Wind
/// (`TerrainScatter.sway`). On the meadow at eye height towards the
/// boulders and the mountains, a gusting wind across it (0.4, gust 0.7,
/// along +x) 1.5 s in: the tufts lean downwind, further where a gust
/// passes, the boulders' shadows on them, the woods' trees swaying with
/// them. At the compatibility tier the clipmap and the scatter take their
/// fallbacks.
pub fn grass(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = island_view(View::Near)?;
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
        lod_materials: Default::default(),
        instances: None,
        scatter: grass_scatter(),
        impostor: None,
        with: None,
        lods: Default::default(),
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
    crate::stage::clock::blow(&mut scene);
    g.scene = scene;
    Ok(())
}
