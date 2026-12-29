//! Origin Engine navigation: pathfinding on grids and on a
//! Detour-grade tiled navmesh (built via `rerecast`), flow fields for crowds,
//! steering behaviours, and the `og.nav` system that moves agents, all
//! deterministic (ordered ties, scalar math, the engine's own trigonometry)
//! and covered by snapshots.
//!
//! | Module | What it holds |
//! |---|---|
//! | [`grid`] | [`Grid`] (costs 0 blocked, 1–255), A* and jump point search with no corner cutting, line-of-sight smoothing |
//! | [`flow`] | [`FlowField`]: Dijkstra from target cells, a direction per cell, bilinear sampling |
//! | [`ground`] | [`Ground`]: the cells (og.voxels) a grid or a navmesh follows as they are dug and built on |
//! | [`mesh`] | [`NavMesh`] (Detour-grade tiles of convex polygons via `rerecast`, `DetailMesh` heights, 16-bit `BVTree`, clipped cross-tile `ExtLink` portals, generational `PolyRef` salts, streaming `add_tile`/`remove_tile`, synchronous & time-sliced A*, single-tile LZ4 dynamic rebuilds, off-mesh [`Link`]s) |
//! | [`shape`] | [`Shape`]: boxes, turned boxes, cylinders and convex prisms, their cell test and byte form |
//! | [`cooked`] | [`cooked::BundleNav`]: a cooked `og.NavMesh` blob decoded into grid metadata, tiles, areas and links |
//! | `bake` (feature `bake`) | the Recast voxeliser og-cook runs: triangles to per-tile LZ4-compressed eroded compact heightfields ([`BakedGrid`]) |
//! | [`crate::steer`] | seek, flee, arrive, pursue, evade, wander, separation, avoidance, accelerate |
//! | [`system`] | the `og.NavAgent` and `og.Steering` records, [`Navs`] (an engine's grids, meshes and fields), [`install`] and the `og.nav` system and state block |
//!
//! The system saves paths, tile salts, active sliced A* queries, and runtime
//! navigation edits with the world; loaded navigation assets stay assets.

#[cfg(feature = "bake")]
pub mod bake;
pub mod cooked;
pub mod flow;
pub mod grid;
pub mod ground;
pub mod mesh;
pub mod shape;
pub mod system;

pub use flow::FlowField;
pub use grid::{Algorithm, BLOCKED, Grid, GridPath, Scratch};
pub use ground::{CellReader, Ground};
pub use mesh::{
    BakedGrid, BvNode, DetailMesh, ExtLink, Filter, Link, LinkKind, MAX_VERTS, MeshPath,
    NODE_BUDGET_PER_TICK, NavGridMeta, NavMesh, NavMeshFact, NavParams, NavRayHit, Obstacle,
    PathLink, PathScratch, Poly, PolyRef, Shape, SlicedPathQuery, SlicedStatus, Tile,
};
pub use system::{
    Crowd, Nav, NavAgent, NavDesc, NavFilter, NavLinkAborted, NavLinkCompleted, NavLinkReached,
    NavSystem, Navs, OFF_PATH, PLANS_PER_TICK, Plan, Plane, Raycaster, STATUS_ARRIVED,
    STATUS_AT_DOOR, STATUS_IDLE, STATUS_MOVING, STATUS_ON_LINK, STATUS_PARTIAL, STATUS_UNREACHABLE,
    SYSTEM_NAME, SharedNavs, Steering, Traverse, enable_crowds, enable_filters, enable_links,
    install, plan, plan_with_scratch,
};
