//! Geometry: procedural shapes and primitives, lines, points, wireframe
//! and debug draw, a large plane's repeated texture, and a cooked model's
//! mesh levels of detail.

use crate::registry::SceneDef;

mod ground_grid;
mod interior;
mod join;
mod lines;
#[cfg(not(target_arch = "wasm32"))]
mod lod;
mod machine;
mod masonry;
mod mesh;
mod pipes;
mod plant;
mod relief;
mod shapes;
#[cfg(not(target_arch = "wasm32"))]
mod stonework;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("geometry-shapes", shapes::shapes),
    SceneDef::new("geometry-masonry", masonry::masonry).variants(masonry::VARIANTS),
    SceneDef::new("geometry-relief", relief::relief).variants(relief::VARIANTS),
    SceneDef::new("geometry-join", join::join).variants(join::VARIANTS),
    SceneDef::new("geometry-machine", machine::machine),
    SceneDef::new("geometry-pipes", pipes::pipes).variants(pipes::VARIANTS),
    SceneDef::new("geometry-plant", plant::plant_scene).variants(plant::VARIANTS),
    SceneDef::new("geometry-interior", interior::interior),
    SceneDef::new("geometry-lines", lines::lines),
    SceneDef::new("geometry-ground-grid", ground_grid::ground_grid),
];

#[cfg(not(target_arch = "wasm32"))]
pub const NATIVE: &[SceneDef] = &[
    SceneDef::new("geometry-lod", lod::lod_levels),
    SceneDef::new("geometry-stonework", stonework::stonework).variants(stonework::VARIANTS),
    SceneDef::new("geometry-tower", stonework::tower).variants(stonework::TOWER_VARIANTS),
];
