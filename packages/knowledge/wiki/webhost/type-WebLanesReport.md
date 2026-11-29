<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`webhost`](../webhost.md) · [index](../index.md)

<a id="type-WebLanesReport"></a>

### `WebLanesReport` (struct)

The lanes available to this module and the work they have performed.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `on` | `boolean` | `false` | — | — | — | Whether parallel work is enabled and available. |
| `threads` | `number` | `0` | — | — | — | Threads available to the pool. |
| `pool` | `string` | `""` | — | — | — | Pool implementation name. |
| `why` | `string` | `""` | — | — | — | Why execution is serial, or empty when parallel. |
| `parallelCalls` | `number` | `0` | — | — | — | Total calls split over the pool. |
| `parallelItems` | `number` | `0` | — | — | — | Total items processed by parallel calls. |
| `sites` | `Readonly<Record<string, WebLaneCount>>` | `{}` | — | — | — | Calls and items by site name. |

```rust
/// The lanes available to this module and the work they have performed.
pub struct WebLanesReport {
    /// Whether parallel work is enabled and available.
    pub on: bool,
    /// Threads available to the pool.
    pub threads: u32,
    /// Pool implementation name.
    pub pool: String,
    /// Why execution is serial, or empty when parallel.
    pub why: String,
    /// Total calls split over the pool.
    pub parallelCalls: f64,
    /// Total items processed by parallel calls.
    pub parallelItems: f64,
    /// Calls and items by site name.
    pub sites: Map<WebLaneCount>,
}
```

<sub>Module `webhost` line 58</sub>
