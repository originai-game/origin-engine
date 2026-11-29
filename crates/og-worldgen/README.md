# og-worldgen

World generation on the CPU, deterministic on native and wasm.

- `region`: the world's sample lattice, regions of it with a halo, and
  fields over a region (one value per sample).
- `edit`: edit layers, hand edits laid over generated results (raise,
  flatten toward a height or the ground's own mean, smooth, heightfield
  stamps, material paint, holes) in areas with a soft falloff, under a
  mask of areas and height and slope bands. Positions are metres in an
  authored frame, never samples, so edits hold when upstream changes. The
  terrain recipe runs each layer as an `edit` stage, and the shapes are
  also the areas of the place edits.
- `place`: the place stages (density from fields, variable-radius
  Poisson by rounds of Matérn II thinning, species by priority and
  footprint, clusters, exclusions, alignment) and their `place.density`
  and `place` stages; instance sets come out as `Layer::Instances`.
- `sample`: sources sampled in the world frame, so adjacent regions and a
  region's halo agree with their neighbours by construction.
- `simulate`: the erosion stages `erode.fluvial` (stream power with lakes
  and deposition) and `erode.thermal`, parallel on og-lanes. Both are
  `Reach::Local`: fluvial erosion is solved on blocks that stand on the
  lattice, so tiles join bit for bit. They write `height`, `wear` and
  `sediment`, and fluvial also writes `flow` (drainage area in m²).
- `analyse`: slope, curvature, wetness (from a `flow` field in m², such
  as `erode.fluvial` writes) and exposure, each a field over the height's
  region.
- `climate`: temperature from latitude and altitude, and rainfall with
  windward uplift and a rain shadow up to a reach upwind (in samples).
- `classify`: biome weights from an authored table of smooth bands over
  any fields, material weights from each biome's palette, and blend maps
  (the four strongest ids packed in a `u32` and their weights in 255ths).
- `terrain`: the terrain generator as a `Recipe`: a source (noise and
  mask, or given heights) and steps in the game's order (erosion and
  thermal through `simulate` over the terrain's own region, terraces,
  shore, flow, rivers, clamp, channels, preservation and the material
  control map: rules of bands over height, slope, convexity, wetness,
  moisture, flow, exposure and world-space noise, each band's edge broken
  up by its input's own noise, normalised through `classify`; and edit
  layers over the heights, control map and holes as they stand), each a
  node of the stage graph.
  `file.terrain` cooks it and `og.procgen.heightmap` runs it.
- `grid`: 2D generators over integer grids, each a plain function and a
  stage: cellular caves (chunks join by cell index), room graphs of
  prefab rooms with lock-and-key data, and the overlapping WFC model;
  `og.procgen.caves`, `roomGraph` and `wfcOverlap` run them. The simple
  tiled model and chunked solving are `og-core`'s (`og_core::procgen`).

The analyse, climate and classify kernels each have a stage (`slope`,
`curvature`, `wetness`, `exposure`, `temperature`, `rainfall`, `biomes`,
`materials`). Slope, curvature, wetness and exposure reach one sample;
rainfall reaches its `reach` (at least one); temperature, biomes and
materials read only the sample itself.

Noise itself is `og-core`'s (`og_core::noise`).

## Stages

A stage is a parameter struct that implements `graph::Stage`:

- `kind()`: its name, as the descriptor and the preview name it.
- `reads()` and `writes()`: its input and output slot names, in the order
  `run` receives and returns them.
- `reach()`: `Local(r)` when each output sample reads inputs at most `r`
  lattice samples (not metres) away (the graph then gives it `r` more halo, so tiles join
  exactly), or `Global` for erosion, flow and rivers, which run over the
  whole region they are given.
- `params(&mut StableHasher)`: every field that changes the output. It is
  the stage's part of the cache key, so a field it leaves out is a stale
  cache.
- `run(&Context, &[&Layer]) -> Result<Vec<Layer>, String>`: the outputs
  over `cx.region` (its halo included), from inputs over that region grown
  by the reach. `Context` carries the lattice, the region and the seed.

A `Layer` is a `Number(f64)`; an `F32`, `U32`, `U8` or `Rgba8` field over
the region's samples or its cells (one fewer each way); a `Mesh` in the
world frame, which the graph never crops, so a stage writes its interior's
triangles; or a `Table` of named `u32` columns for records off the grid. A
stage's kernel stays a plain function over `Field`s; the `Stage` impl only
names it, hashes its parameters and unwraps its layers.

`Graph::add(stage, &[Port])` wires a stage to earlier nodes' outputs
(`Graph::port(node, "slot")`). `Graph::eval(lattice, region, seed, wanted,
store)` runs only the nodes the wanted ports need whose key is not in the
`Store`; a key covers the kind, parameters, lattice, region, seed and the
keys of its inputs, so editing a stage re-runs it and what follows it.
`Graph::eval_observed` also shows each node's outputs as they are ready,
for previews and timings; the graph keeps a node's outputs only until its
last reader has run.
