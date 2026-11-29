<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-ThermalErosionDesc"></a>

### `ThermalErosionDesc` (desc struct)

CFL-stable mass-conserving talus thermal erosion pass. The scree it lays (what slumps onto a sample and stays) is the materials' `talus` input.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `talus` | `number` | `35` | 0 … 89 | `deg` | — | Angle of repose above which rock/soil slumps. |
| `iterations` | `number` | `20` | 0 … 10000 | — | — | Relaxation passes. |
| `rate` | `number` | `0.5` | 0 … 1 | — | — | Fraction of excess height moved per pass. |
| `strata` | `StrataDesc` | `{}` | — | — | — | The bedrock the ground is cut from (none by default: all of it loose). |

```rust
/// CFL-stable mass-conserving talus thermal erosion pass. The scree it lays (what slumps onto a sample and stays) is the materials' `talus` input.
#[og::desc]
pub struct ThermalErosionDesc {
    /// Angle of repose above which rock/soil slumps.
    #[og::default(35)]
    #[og::min(0)]
    #[og::max(89)]
    #[og::unit(deg)]
    pub talus: f32,
    /// Relaxation passes.
    #[og::default(20)]
    #[og::min(0)]
    #[og::max(10000)]
    pub iterations: u32,
    /// Fraction of excess height moved per pass.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    pub rate: f32,    /// The bedrock the ground is cut from (none by default: all of it loose).
    pub strata: StrataDesc,
}
```

<sub>Module `procgen` line 988</sub>
