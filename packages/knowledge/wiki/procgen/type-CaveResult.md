<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-CaveResult"></a>

### `CaveResult` (struct)

What og.procgen.caves made, row-major from the top.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `cells` | `Uint8Array` | — | — | — | — | 1 wall, 0 open. |
| `regions` | `Uint32Array` | — | — | — | — | Each open cell's 4-connected region within this grid, from 1 in the order a row-major scan meets them; 0 for walls. |
| `sizes` | `Uint32Array` | — | — | — | — | Each region's cell count (region k at index k - 1). |

```rust
/// What og.procgen.caves made, row-major from the top.
pub struct CaveResult {
    /// 1 wall, 0 open.
    pub cells: Uint8Array,
    /// Each open cell's 4-connected region within this grid, from 1 in the order a row-major scan meets them; 0 for walls.
    pub regions: Uint32Array,
    /// Each region's cell count (region k at index k - 1).
    pub sizes: Uint32Array,
}
```

<sub>Module `procgen` line 653</sub>
