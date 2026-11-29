<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-WfcDesc"></a>

### `WfcDesc` (desc struct)

Wave function collapse, the simple tiled model with AC-4 constraint propagation and Shannon entropy cell selection: a grid filled with tiles whose edges all fit; a dead end restarts on a fork of the seed.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `seed` | `number` | `0` | — | — | — | The stream's seed: `world.resource(og.Rng)`'s value `.fork("village").seed`. |
| `width` | `number` | `16` | 1 … 4096 | — | — | Columns (at most 1,048,576 cells solved at once, 16,777,216 in chunks). |
| `height` | `number` | `16` | 1 … 4096 | — | — | Rows. |
| `tiles` | `readonly WfcTile[]` | `[]` | — | — | — | The tiles (with rotations, at most 1,024 variants). |
| `fixed` | `readonly WfcCell[]` | `[]` | — | — | — | Cells decided before the first draw. |
| `allowed` | `readonly (readonly number[])[]` | `[]` | — | — | — | Optional width × height row-major domains of allowed tile indices. Every supplied domain must be nonempty; rotations remain available. Use an authored empty tile to constrain excluded regions, not an implicit wall preset. Fixed cells must also satisfy their domain. |
| `wrap` | `boolean` | `false` | — | — | — | The edges wrap round (a tiling texture). |
| `attempts` | `number` | `10` | 1 … 1000 | — | — | Tries before refusing (per chunk). |
| `chunk` | `number` | `0` | ≤ 1024 | — | — | Solve in square chunks of this many cells a side, row by row from the top left, each on the seed's fork `chunk-<cx>-<cy>` with the cells of chunks already solved fixed, so every chunk border fits (0: the whole grid at once; a wrapped grid needs 0). |

```rust
/// Wave function collapse, the simple tiled model with AC-4 constraint propagation and Shannon entropy cell selection: a grid filled with tiles whose edges all fit; a dead end restarts on a fork of the seed.
#[og::desc]
pub struct WfcDesc {
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("village").seed`.
    pub seed: u32,
    /// Columns (at most 1,048,576 cells solved at once, 16,777,216 in chunks).
    #[og::default(16)]
    #[og::min(1)]
    #[og::max(4096)]
    pub width: u32,
    /// Rows.
    #[og::default(16)]
    #[og::min(1)]
    #[og::max(4096)]
    pub height: u32,
    /// The tiles (with rotations, at most 1,024 variants).
    pub tiles: List<WfcTile>,
    /// Cells decided before the first draw.
    pub fixed: List<WfcCell>,
    /// Optional width × height row-major domains of allowed tile indices. Every supplied domain must be nonempty; rotations remain available. Use an authored empty tile to constrain excluded regions, not an implicit wall preset. Fixed cells must also satisfy their domain.
    pub allowed: List<List<u32>>,
    /// The edges wrap round (a tiling texture).
    pub wrap: bool,
    /// Tries before refusing (per chunk).
    #[og::default(10)]
    #[og::min(1)]
    #[og::max(1000)]
    pub attempts: u32,
    /// Solve in square chunks of this many cells a side, row by row from the top left, each on the seed's fork `chunk-<cx>-<cy>` with the cells of chunks already solved fixed, so every chunk border fits (0: the whole grid at once; a wrapped grid needs 0).
    #[og::max(1024)]
    pub chunk: u32,
}
```

<sub>Module `procgen` line 558</sub>
