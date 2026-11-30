<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-WfcOverlapCell"></a>

### `WfcOverlapCell` (struct)

An output cell of og.procgen.wfcOverlap fixed before generation starts (an entrance, a neighbour chunk's border).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `x` | `number` | `0` | — | — | — | The column. |
| `y` | `number` | `0` | — | — | — | The row. |
| `value` | `number` | `0` | — | — | — | Its value, one the sample holds. |

```rust
/// An output cell of og.procgen.wfcOverlap fixed before generation starts (an entrance, a neighbour chunk's border).
pub struct WfcOverlapCell {
    /// The column.
    pub x: u32,
    /// The row.
    pub y: u32,
    /// Its value, one the sample holds.
    pub value: u32,
}
```

<sub>Module `procgen` line 825</sub>
