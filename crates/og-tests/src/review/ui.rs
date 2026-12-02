//! The UI pass: shapes, paths, paints, compositing, glass, ground and world
//! UI, panels, and the cooked vectors and Rive artboards.

use crate::registry::{SceneDef, Tier, Variant};

mod compositing;
#[cfg(not(target_arch = "wasm32"))]
mod cooked;
mod glass;
mod ground;
mod overlay;
mod paints;
mod paths;
mod shapes;
mod world;

pub const SCENES: &[SceneDef] = &[
    // The mini-game tier's frame of its own: the UI pass without MRT
    // (packages/engine/tests/web/color-vision.ts draws it).
    SceneDef::new("ui-shapes", shapes::shapes).tiers(&[Tier::MiniGame]),
    SceneDef::new("ui-paths", paths::paths),
    SceneDef::new("ui-paints", paints::paints),
    SceneDef::new("ui-compositing", compositing::compositing),
    SceneDef::new("ui-glass", glass::glass).variants(&[
        Variant::look("bright", glass::bright),
        Variant::look("dark", glass::dark),
        Variant::path("dialog", glass::dialog),
        Variant::path("fallback", glass::fallback),
    ]),
    SceneDef::new("ui-ground", ground::ground),
    SceneDef::new("ui-world", world::world),
    SceneDef::new("ui-panel", world::panel),
];

#[cfg(not(target_arch = "wasm32"))]
pub const NATIVE: &[SceneDef] = &[
    SceneDef::new("ui-vector", cooked::vector),
    SceneDef::new("ui-rive", cooked::rive),
];
