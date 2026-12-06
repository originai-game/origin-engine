//! `og.procgen`: deterministic procedural generation over the wire (noise,
//! gradients, curl, Worley, Poisson-disk, BSP dungeons, cellular caves,
//! room graphs, AC-4 WFC (simple tiled and overlapping, chunked), eroded
//! heightmaps, procedural plants, and Voronoi mesh fracture). Each call is a
//! pure function of its desc (including its seed), so it needs no world.

mod building;
mod edit;
pub mod flipbook;
mod fracture;
mod grid;
mod noise;
pub mod pixel_art;
mod place;
mod plant;
pub mod road_surface;
mod rock;
mod spline;
mod terrain;
pub mod vfx_pack;
mod volume;

pub use building::{building_of, og_procgen_building, og_procgen_modular};
pub use edit::{edit_layer, edit_shape};
pub use fracture::og_procgen_fracture;
pub use grid::{
    og_procgen_bsp, og_procgen_caves, og_procgen_poisson_disk, og_procgen_room_graph,
    og_procgen_wfc, og_procgen_wfc_overlap,
};
pub use noise::{
    og_procgen_curl_noise, og_procgen_noise, og_procgen_noise_grad, og_procgen_noise_grid,
    og_procgen_worley,
};
pub use place::{og_procgen_place, place_edits};
pub use plant::og_procgen_plant;
pub use rock::rock;
pub use spline::{
    corridor_section, og_procgen_spline_along, og_procgen_spline_conform, og_procgen_spline_ribbon,
    spline_along,
};
pub use terrain::{
    og_procgen_heightmap, og_procgen_terrain_tile, settlement, terrain_recipe, terrain_tiled,
};
pub use volume::og_procgen_terrain_volume;

#[cfg(feature = "offline")]
#[rustfmt::skip]
#[path = "generated/dispatch.rs"]
mod dispatch;
#[cfg(feature = "offline")]
pub use dispatch::{FUNCTIONS, MODULE_SOURCE, invoke};
