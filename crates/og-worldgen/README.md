# og-worldgen

World generation on the CPU, deterministic on native and wasm.

- `region`: the world's sample lattice, regions of it with a halo, and
  fields over a region (one value per sample).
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
- `terrain`: the terrain generator's stages (noise and mask, erosion
  through `simulate`, terraces, shore, rivers, channels, preservation and
  biome control maps), which `file.terrain` cooks and
  `og.procgen.heightmap` runs.
- `grid`: 2D generators over integer grids, each a plain function and a
  stage: cellular caves (chunks join by cell index), room graphs of
  prefab rooms with lock-and-key data, and the overlapping WFC model;
  `og.procgen.caves`, `roomGraph` and `wfcOverlap` run them. The simple
  tiled model and chunked solving are `og-core`'s (`og_core::procgen`).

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
