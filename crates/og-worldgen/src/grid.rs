//! 2D generators over integer grids: cellular caves over regions of the
//! cell lattice, room graphs of prefab rooms with lock-and-key data, and the
//! overlapping wave function collapse model (the simple tiled model and the
//! chunked solver are og-core's). Each is a plain function of its desc,
//! and each desc is also its graph stage (`stages`).

pub mod caves;
pub mod overlap;
pub mod rooms;
mod stages;

pub use caves::{Caves, caves, regions};
pub use overlap::{Overlap, OverlapOut, overlap};
pub use rooms::{PlacedRoom, RoomDoor, RoomEdge, RoomGraph, RoomLayout, RoomPrefab, room_graph};
