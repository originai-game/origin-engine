//! `og.procgen`: deterministic procedural generation over the wire (noise,
//! gradients, curl, Worley, Poisson-disk, BSP dungeons, cellular caves,
//! room graphs, AC-4 WFC (simple tiled and overlapping, chunked), eroded
//! heightmaps, procedural plants, and Voronoi mesh fracture). Each call is a
//! pure function of its desc (including its seed), so it needs no world.

mod arch;
mod bark;
mod bridge;
mod building;
mod climb;
mod coat;
mod creature;
mod dress;
mod edit;
mod fracture;
mod gear;
mod grid;
mod ground;
mod landscape;
mod litter;
mod machine;
mod noise;
mod outcrop;
mod pipes;
mod place;
mod plant;
mod prop;
mod riparian;
mod riverbed;
mod rock;
mod spline;
#[cfg(not(target_arch = "wasm32"))]
mod stages;
mod succession;
mod surface;
mod terrain;
mod volume;
mod weathering;

pub use arch::og_procgen_arch;
pub use bark::og_procgen_bark_relief;
pub use bridge::{stone_bridge, stone_works};
pub use building::{building_of, og_procgen_building, og_procgen_modular};
pub use climb::og_procgen_climb;
pub use coat::og_procgen_coat;
pub use creature::{creature_plan, og_procgen_creature};
pub use dress::og_procgen_dress;
pub use edit::{edit_layer, edit_shape};
pub use fracture::og_procgen_fracture;
pub use gear::og_procgen_gear;
pub use grid::{
    og_procgen_bsp, og_procgen_caves, og_procgen_poisson_disk, og_procgen_room_graph,
    og_procgen_wfc, og_procgen_wfc_overlap,
};
pub use ground::{og_procgen_grass_tufts, og_procgen_gravel, og_procgen_ground_relief};
pub use landscape::og_procgen_landscape;
pub use litter::og_procgen_litter;
pub use machine::og_procgen_machine;
pub use noise::{
    og_procgen_curl_noise, og_procgen_noise, og_procgen_noise_grad, og_procgen_noise_grid,
    og_procgen_worley,
};
pub use outcrop::og_procgen_outcrop;
pub use pipes::og_procgen_pipes;
pub use place::{og_procgen_place, place_edits};
pub use plant::{og_procgen_herb_cards, og_procgen_plant};
pub use prop::{CANDELA, StuffLook, og_procgen_prop, prop_desc, stuff_look};
pub use riparian::og_procgen_riparian;
pub use riverbed::og_procgen_riverbed;
pub use rock::rock;
pub use spline::{
    corridor_section, corridor_vary, og_procgen_spline_along, og_procgen_spline_conform,
    og_procgen_spline_ribbon, spline_along,
};
#[cfg(not(target_arch = "wasm32"))]
pub use stages::DiskStore;
pub use succession::{og_procgen_succession, succession};
pub use surface::{drawn, og_procgen_surface, surface};
pub use terrain::{
    TerrainTiles, age_cliffs, aging, og_procgen_basin, og_procgen_heightmap,
    og_procgen_terrain_tile, settlement, sills, soft_ground, terrain_recipe, terrain_styled,
    terrain_tiled, terrain_water, tint_cliffs, tracks,
};
pub use volume::og_procgen_terrain_volume;
pub use weathering::og_procgen_weathering;

#[cfg(feature = "offline")]
#[rustfmt::skip]
#[path = "generated/dispatch.rs"]
mod dispatch;
#[cfg(feature = "offline")]
pub use dispatch::{FUNCTIONS, MODULE_SOURCE, invoke};
