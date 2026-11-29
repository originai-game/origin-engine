<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EnginePerfData"></a>

### `EnginePerfData` (struct)

Recorded performance statistics.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `frames` | `number` | `0` | — | — | — | Frames recorded. |
| `ticks` | `number` | `0` | — | — | — | Ticks recorded. |
| `lines` | `readonly EnginePerfLine[]` | `[]` | — | — | — | Frame and stage statistics. |
| `costs` | `readonly EnginePerfCost[]` | `[]` | — | — | — | Isolated pass costs. |
| `hitches` | `readonly EnginePerfHitch[]` | `[]` | — | — | — | Hitch causes. |
| `sites` | `readonly EnginePerfSite[]` | `[]` | — | — | — | GPU traffic call sites. |
| `draws` | `number` | `0` | — | — | — | Median draw count. |
| `triangles` | `number` | `0` | — | — | — | Median triangle count. |

```rust
/// Recorded performance statistics.
pub struct EnginePerfData {
    /// Frames recorded.
    pub frames: u32,
    /// Ticks recorded.
    pub ticks: f64,
    /// Frame and stage statistics.
    pub lines: List<EnginePerfLine>,
    /// Isolated pass costs.
    pub costs: List<EnginePerfCost>,
    /// Hitch causes.
    pub hitches: List<EnginePerfHitch>,
    /// GPU traffic call sites.
    pub sites: List<EnginePerfSite>,
    /// Median draw count.
    pub draws: f64,
    /// Median triangle count.
    pub triangles: f64,
}
```

<sub>Module `game` line 301</sub>
