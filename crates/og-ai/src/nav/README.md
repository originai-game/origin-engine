# Navigation

Grid and navmesh pathfinding, crowd flow fields, steering and the `og.nav`
agent system. This module belongs to `og-ai`; the `bake` feature is cook-only.

- `grid.rs`, `flow.rs`: weighted grids, A*/JPS and shared flow fields.
- `mesh/`: tiled heightfields, contours, polygons, queries and obstacle rebuilds.
- `bake.rs`: triangle rasterisation and walkability filtering.
- `../steer/`, `system/`: steering and ECS agent planning/movement.

The system saves paths and runtime navigation edits with the world; loaded
navigation assets remain assets. The generated `og.nav` API owns game-facing
fields. Public Rust integration coverage is in `crates/og-ai/tests/nav.rs`.
