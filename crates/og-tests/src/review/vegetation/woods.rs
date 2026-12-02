//! The island's woods from the ground and over them (its oaks and pines
//! grown over its woodland layer, `crate::review::terrain::meadow`, a
//! default og.Grass on its grass): `vegetation-woods` at a stand's edge,
//! with `@under` inside the stand and `@canopy` over it.

use crate::registry::GfxScene;
use crate::review::terrain::island::camera_at;
use crate::review::terrain::meadow::{MEADOW_EYE, View, island_view};
use crate::stage::island::{WOODLAND, island_height};
use glam::{Mat4, Vec2, Vec3};
use og_render::{Grass, GrassDraw, RenderScene, ScatterClearing};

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
