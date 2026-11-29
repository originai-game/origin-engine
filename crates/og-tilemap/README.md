# og-tilemap

Tilesets, layered maps, animated tiles, auto-tiling and deterministic runtime
edits. The cook consumes checked `file.tileset`/`file.tilemap` TS declarations
and Tiled/LDtk imports; runtime loaders read binary assets.

[`src/lib.rs`](src/lib.rs) exports tileset definitions, map data and `MapState`.
State tracks edited cells, re-resolves neighbouring terrain and builds chunked
sprite quads and collision geometry. Its codec saves changes relative to the
asset. Cells are x-right/y-down from the map's top-left; map-local world y is up.
Exact author declarations are in `og api show file:tileset` and `file:tilemap`.
