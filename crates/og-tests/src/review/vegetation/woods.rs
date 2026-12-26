//! The island's woods from the ground and over them (its oaks and pines
//! grown over its woodland layer, `crate::review::terrain::meadow`, a
//! default og.Grass on its grass): `vegetation-woods` at a stand's edge,
//! with `@under` inside the stand, `@canopy` over it and `@shore` by the
//! lake, where each cover grows by its site.

use crate::registry::GfxScene;
use crate::review::terrain::island::camera_at;
use crate::review::terrain::meadow::{MEADOW_EYE, View, island_view};
use crate::stage::island::{LAKE, LAKE_LEVEL, WOODLAND, grass_scatter, grass_tuft, island_height};
use glam::{Mat4, Vec2, Vec3};
use og_render::{
    Grass, GrassDraw, Material, RenderScene, ScatterClearing, ScatterDraw, TerrainScatter,
};

/// The woodland layer's weight on the island at world `p` (xz).
fn woodland(scene: &RenderScene, p: Vec2) -> f32 {
    let handle = scene.world.terrains[0].terrain;
    scene
        .terrain(handle)
        .map_or(0.0, |data| data.control_at(p)[WOODLAND])
}

/// The heart of the stand nearest the near camera: the nearest point (on a
/// 4 m grid within 400 m) whose ground 24 m round is all woodland.
fn heart(scene: &RenderScene) -> Result<Vec2, String> {
    let ring: Vec<Vec2> = (0..12)
        .map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 12.0) * 24.0)
        .chain([Vec2::ZERO])
        .collect();
    let mut best: Option<(f32, Vec2)> = None;
    for gz in -100..=100 {
        for gx in -100..=100 {
            let p = MEADOW_EYE + Vec2::new(gx as f32, gz as f32) * 4.0;
            let d = (p - MEADOW_EYE).length();
            if d > 400.0 || best.is_some_and(|b| b.0 <= d) {
                continue;
            }
            if ring.iter().all(|&r| woodland(scene, p + r) > 0.9) {
                best = Some((d, p));
            }
        }
    }
    best.map(|b| b.1)
        .ok_or_else(|| "no stand of the island's woods near the meadow".into())
}

/// Where the stand round `heart` gives way to the grass towards the near
/// camera: the first point from its heart where the woodland is gone.
fn edge(scene: &RenderScene, heart: Vec2) -> Vec2 {
    let towards = (MEADOW_EYE - heart).normalize();
    (0..400)
        .map(|m| heart + towards * m as f32)
        .find(|&p| woodland(scene, p) < 0.1)
        .unwrap_or(MEADOW_EYE)
}

/// The ground under `p` (xz), raised `up` metres.
fn over(p: Vec2, up: f32) -> Vec3 {
    Vec3::new(p.x, island_height(p.x, p.y) + up, p.y)
}

/// The stand's heart and its edge towards the near camera.
fn stand(scene: &RenderScene) -> Result<(Vec2, Vec2), String> {
    let heart = heart(scene)?;
    Ok((heart, edge(scene, heart)))
}

/// `vegetation-woods`: a stand's edge (S1 of the vegetation review: the
/// grass and its blades meeting the woods' floor, the trees thinning and
/// shrinking across the edge, their shadows on the meadow) at eye height
/// 25 m out on the meadow, looking into the stand.
pub fn woods(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = island_view(View::Near)?;
    scene.world.grass.push(GrassDraw {
        terrain: 0,
        grass: Grass::default(),
    });
    let (heart, edge) = stand(&scene)?;
    let out = (edge - heart).normalize();
    scene.frame.camera = camera_at(over(edge + out * 25.0, 1.7), over(heart, 5.0));
    g.scene = scene;
    Ok(())
}

/// `vegetation-woods@under`: under the stand's canopy at eye height, from
/// its heart towards its edge: the trunks, the woods' floor in their
/// shade, the meadow bright beyond. The eye stands in a clearing 10 m
/// across (og.CoverClearing), as a path through a wood keeps one, so no
/// tree grows through it.
pub fn under(g: &mut GfxScene) -> Result<(), String> {
    let (heart, edge) = stand(&g.scene)?;
    let eye = over(heart, 1.7);
    g.scene.world.scatter_clearings.push(ScatterClearing {
        transform: Mat4::from_translation(eye),
        size: Vec3::new(10.0, 20.0, 10.0),
    });
    g.scene.frame.camera = camera_at(eye, over(edge, 2.5));
    Ok(())
}

/// `vegetation-woods@canopy`: the stand from 40 m over the meadow at its
/// edge: the crowns from above, the woodland's floor between them, the
/// stand's outline over the grass.
pub fn canopy(g: &mut GfxScene) -> Result<(), String> {
    let (heart, edge) = stand(&g.scene)?;
    let out = (edge - heart).normalize();
    g.scene.frame.camera = camera_at(over(edge + out * 30.0, 40.0), over(heart, 0.0));
    Ok(())
}

/// Where the lake's bank rises out of the water towards the meadow, and
/// the way inland from there (xz).
fn bank() -> (Vec2, Vec2) {
    let inland = (MEADOW_EYE - LAKE).normalize();
    let shore = (0..400)
        .map(|m| LAKE + inland * m as f32)
        .find(|p| island_height(p.x, p.y) > LAKE_LEVEL)
        .unwrap_or(LAKE);
    (shore, inland)
}

/// `vegetation-woods@shore`: the lake's bank, the meadow above it and the
/// woods' edge beyond, each cover grown by its site (og-cover's `chance`).
/// The sward grows on the meadow and on the woods' floor alike but under
/// little canopy: it thins and shortens under the woods' edge and is gone
/// under their crowns, where ferns that want the shade take the floor.
/// Reeds grow from the bank's foot to half a metre of water and nowhere
/// else, and the woods keep 0.3 m above the lake. From 9 m over the bank
/// along the shore: the reeds a band on the waterline, the beach bare,
/// the ferns coming in under the first trees with no bare ring round the
/// woods, no tree standing in the lake.
pub fn shore(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    let (shore, inland) = bank();
    let along = Vec2::new(-inland.y, inland.x);
    // The woods keep 0.3 m above the lake.
    for d in &mut scene.world.scatters {
        d.scatter.water_depth[1] = -0.3;
    }
    let floor = 1 | 1 << WOODLAND;
    scene.world.grass.clear();
    scene.world.grass.push(GrassDraw {
        terrain: 0,
        grass: Grass {
            layers: floor,
            shade: [0.0, 0.3],
            shade_fade: 0.4,
            ..Default::default()
        },
    });
    scene.world.grass.push(GrassDraw {
        terrain: 0,
        grass: Grass {
            layers: 0,
            density: 110.0,
            height: 1.5,
            height_variation: 0.35,
            width: 0.028,
            tip_width: 0.4,
            crossed: true,
            curve: 0.15,
            lean: 0.12,
            clump_size: 0.7,
            tufts: 0.3,
            base_color: Vec3::new(0.05, 0.09, 0.03),
            tip_color: Vec3::new(0.33, 0.42, 0.17),
            water_depth: [-0.3, 0.5],
            seed: 7,
            ..Default::default()
        },
    });
    // Ferns: the island's tufts, broad and dark, under the canopy only.
    let tuft = scene.add_mesh(grass_tuft());
    let leaf = scene.add_material(Material {
        base_color: [0.09, 0.2, 0.07, 1.0],
        roughness: 0.8,
        ..Default::default()
    });
    scene.world.scatters.push(ScatterDraw {
        id: 0,
        terrain: 0,
        mesh: tuft,
        material: leaf,
        lod_materials: Default::default(),
        instances: None,
        impostor: None,
        with: None,
        lods: Default::default(),
        scatter: TerrainScatter {
            layers: floor,
            density: 1.6,
            scale: [1.6, 2.6],
            shade: [0.45, 1.0],
            shade_fade: 0.25,
            seed: 5,
            ..grass_scatter()
        },
    });
    let eye = shore + inland * 8.0 - along * 10.0;
    let look = shore + inland * 26.0 + along * 60.0;
    scene.frame.camera = camera_at(over(eye, 9.0), over(look, 1.0));
    Ok(())
}
