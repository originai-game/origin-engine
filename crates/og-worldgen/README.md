# og-worldgen

Deterministic CPU world generation over regions of the world's sample lattice:
sources sampled in the world frame (`sample`), edit layers (`edit`), placement
(`place`), erosion (`simulate`), terrain analysis, climate and biome
classification, the terrain `Recipe` that `file.terrain` cooks (`terrain`), and
2D grid generators (`grid`). Noise is `og_core::noise`.

## Stages

A stage implements `graph::Stage`: `kind`, `reads`/`writes` slot names,
`reach` (`Local(r)` samples of halo, or `Global`), `params` (every field that
changes output; it is the cache key) and `run`. `Graph::add` wires stages;
`Graph::eval` runs only nodes whose key is missing from the `Store`, and
`Graph::eval_observed` also reports each node's outputs.
