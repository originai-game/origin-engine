<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-WfcTile"></a>

### `WfcTile` (struct)

A tile for og.procgen.wfc: its weight and the socket on each edge. Two tiles may sit side by side when the sockets on their shared edge are equal (a road edge meets a road edge).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `weight` | `number` | `1` | ≥ 0 | — | — | How often it is drawn against the others that fit. |
| `up` | `number` | `0` | — | — | — | The socket on its top edge. |
| `right` | `number` | `0` | — | — | — | The socket on its right edge. |
| `down` | `number` | `0` | — | — | — | The socket on its bottom edge. |
| `left` | `number` | `0` | — | — | — | The socket on its left edge. |
| `rotations` | `boolean` | `false` | — | — | — | It also comes turned 90°, 180° and 270° clockwise (its sockets with it; turns that look the same count once). |

```rust
/// A tile for og.procgen.wfc: its weight and the socket on each edge. Two tiles may sit side by side when the sockets on their shared edge are equal (a road edge meets a road edge).
pub struct WfcTile {
    /// How often it is drawn against the others that fit.
    #[og::default(1)]
    #[og::min(0)]
    pub weight: f32,
    /// The socket on its top edge.
    pub up: u32,
    /// The socket on its right edge.
    pub right: u32,
    /// The socket on its bottom edge.
    pub down: u32,
    /// The socket on its left edge.
    pub left: u32,
    /// It also comes turned 90°, 180° and 270° clockwise (its sockets with it; turns that look the same count once).
    pub rotations: bool,
}
```

<sub>Module `procgen` line 547</sub>
