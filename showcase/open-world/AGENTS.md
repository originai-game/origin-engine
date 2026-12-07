# Vaelen Reach (`showcase/open-world`)

Open micro-world island exploration showcasing Origin Engine's modern worldgen, traversal, atmosphere, and reactive HUD APIs:

- **Procedural island & persisted semantics**: `content/terrain/island.ts` generates terrain with erosion, water, roads, sites, plots, and materials; startup queries `og.terrain.sites` and `og.terrain.roads`.
- **Carved grotto volumes**: `og.procgen.terrainVolume` extracts a coastal tunnel + arch mesh placed via `og.TerrainStamp` and `trimesh` collider.
- **Traversal & atmosphere**: Sprint + air glider with stamina, shoreline `og.Water` + `og.Sea`, dynamic weather (`KeyR`) and time-of-day (`KeyT`).
- **0-FFI reactive HUD**: `Compass`, `Minimap`, `ObjectiveList`, and stamina `HudBar` via `useRecord` and `useResource`.
- **Playtests**: `og test .` runs `tests/explore.og.ts`.
