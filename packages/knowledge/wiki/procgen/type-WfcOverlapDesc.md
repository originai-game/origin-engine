<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-WfcOverlapDesc"></a>

### `WfcOverlapDesc` (desc struct)

Wave function collapse, the overlapping model (Gumin 2016): the patterns are the sample's `n` × `n` windows weighted by how often they occur, and two patterns sit side by side when they agree where they overlap, so the output looks locally like the sample.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `seed` | `number` | `0` | — | — | — | The stream's seed: `world.resource(og.Rng)`'s value `.fork("texture").seed`. |
| `sample` | `Uint32Array` | — | — | — | — | The sample's values (tile ids, colours, anything), row-major from the top. |
| `sampleWidth` | `number` | `0` | — | — | — | The sample's columns. |
| `sampleHeight` | `number` | `0` | — | — | — | The sample's rows. |
| `n` | `number` | `3` | 2 … 5 | — | — | The pattern side. |
| `symmetry` | `number` | `1` | 1 … 8 | — | — | How many of each window's eight turns and mirrors count: 1 as is, 2 with its mirror, 8 all. |
| `periodicSample` | `boolean` | `false` | — | — | — | The sample's windows wrap round its edges. |
| `width` | `number` | `48` | 2 … 4096 | — | — | Output columns. |
| `height` | `number` | `48` | 2 … 4096 | — | — | Output rows. |
| `wrap` | `boolean` | `false` | — | — | — | The output wraps round its edges. |
| `fixed` | `readonly WfcOverlapCell[]` | `[]` | — | — | — | Output cells decided before the first draw. |
| `attempts` | `number` | `10` | 1 … 1000 | — | — | Tries before refusing (per chunk). |
| `chunk` | `number` | `0` | ≤ 1024 | — | — | Solve in chunks of this many patterns a side as og.procgen.wfc's chunk (0: at once; a wrapped output needs 0). |

```rust
/// Wave function collapse, the overlapping model (Gumin 2016): the patterns are the sample's `n` × `n` windows weighted by how often they occur, and two patterns sit side by side when they agree where they overlap, so the output looks locally like the sample.
#[og::desc]
pub struct WfcOverlapDesc {
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("texture").seed`.
    pub seed: u32,
    /// The sample's values (tile ids, colours, anything), row-major from the top.
    pub sample: Uint32Array,
    /// The sample's columns.
    pub sampleWidth: u32,
    /// The sample's rows.
    pub sampleHeight: u32,
    /// The pattern side.
    #[og::default(3)]
    #[og::min(2)]
    #[og::max(5)]
    pub n: u32,
    /// How many of each window's eight turns and mirrors count: 1 as is, 2 with its mirror, 8 all.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(8)]
    pub symmetry: u32,
    /// The sample's windows wrap round its edges.
    pub periodicSample: bool,
    /// Output columns.
    #[og::default(48)]
    #[og::min(2)]
    #[og::max(4096)]
    pub width: u32,
    /// Output rows.
    #[og::default(48)]
    #[og::min(2)]
    #[og::max(4096)]
    pub height: u32,
    /// The output wraps round its edges.
    pub wrap: bool,
    /// Output cells decided before the first draw.
    pub fixed: List<WfcOverlapCell>,
    /// Tries before refusing (per chunk).
    #[og::default(10)]
    #[og::min(1)]
    #[og::max(1000)]
    pub attempts: u32,
    /// Solve in chunks of this many patterns a side as og.procgen.wfc's chunk (0: at once; a wrapped output needs 0).
    #[og::max(1024)]
    pub chunk: u32,
}
```

<sub>Module `procgen` line 816</sub>
