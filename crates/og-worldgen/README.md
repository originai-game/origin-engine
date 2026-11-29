# og-worldgen

World generation on the CPU, deterministic on native and wasm.

- `region`: the world's sample lattice, regions of it with a halo, and
  fields over a region (one value per sample).
- `sample`: sources sampled in the world frame, so adjacent regions and a
  region's halo agree with their neighbours by construction.
- `terrain`: the terrain generator's stages (noise and mask, hydraulic and
  thermal erosion, terraces, shore, rivers, channels, preservation and
  biome control maps), which `file.terrain` cooks and
  `og.procgen.heightmap` runs.

Noise itself is `og-core`'s (`og_core::noise`).
