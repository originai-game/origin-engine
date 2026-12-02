//! The 2 km island's terrain (`crate::stage::island`'s land and layers) as
//! the terrain and water scenes share it: alone in a scene, under the fair
//! afternoon, with its lake, seen through the island's frustum. The meadow
//! on it, its woods and its views are `meadow.rs`'s (native only).

use crate::stage::island::{LAKE, LAKE_LEVEL, island, island_layers};
use crate::stage::light::{afternoon, fair_sky};
use glam::{Vec2, Vec3};
use og_render::{Camera, Projection, RenderScene, Terrain, WaterBody};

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

/// The island's lake (og.Lake, its basin's 360 m square at its level; the
/// land above the level hides the rest), at og.Water's and og.Lake's
/// defaults: the lake medium, its waves the wind's.
pub(crate) fn island_lake() -> WaterBody {
    crate::review::water::forms::lake(Vec3::new(LAKE.x, LAKE_LEVEL, LAKE.y), Vec2::splat(360.0))
}
