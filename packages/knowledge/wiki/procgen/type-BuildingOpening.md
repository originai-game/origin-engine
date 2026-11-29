<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingOpening"></a>

### `BuildingOpening` (struct)

An opening cut through a wall, with its reveals, and the piece placed in it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `0` | ≥ 0.001 | `m` | — | Its width. |
| `height` | `number` | `0` | ≥ 0.001 | `m` | — | Its height. |
| `sill` | `number` | `0` | ≥ 0 | `m` | — | Its bottom above the storey's floor; 0 makes it a door (a walkable threshold, steps down outside the ground floor). |
| `kind` | `number` | `0` | — | — | — | The piece's kind (the game's window or door model), placed at the opening's bottom middle facing out. |
| `depth` | `number` | `0` | ≥ 0 | `m` | — | Metres the piece sits in from the wall's outer face. |
| `dressing` | `BuildingDressing \| null` | `null` | — | — | — | Its frame, fill, sill, lintel and canopy, built as parts; absent, a bare hole for the piece. |

```rust
/// An opening cut through a wall, with its reveals, and the piece placed in it.
pub struct BuildingOpening {
    /// Its width.
    #[og::min(0.001)]
    #[og::unit(m)]
    pub width: f64,
    /// Its height.
    #[og::min(0.001)]
    #[og::unit(m)]
    pub height: f64,
    /// Its bottom above the storey's floor; 0 makes it a door (a walkable threshold, steps down outside the ground floor).
    #[og::min(0)]
    #[og::unit(m)]
    pub sill: f64,
    /// The piece's kind (the game's window or door model), placed at the opening's bottom middle facing out.
    pub kind: u32,
    /// Metres the piece sits in from the wall's outer face.
    #[og::min(0)]
    #[og::unit(m)]
    pub depth: f64,
    /// Its frame, fill, sill, lintel and canopy, built as parts; absent, a bare hole for the piece.
    pub dressing: Option<BuildingDressing>,
}
```

<sub>Module `procgen` line 2278</sub>
