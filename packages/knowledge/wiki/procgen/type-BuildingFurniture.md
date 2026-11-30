<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingFurniture"></a>

### `BuildingFurniture` (struct)

One piece of a furnishing group: its kinds by weight and its `width` × `depth` footprint on the floor (`depth` along the way it faces).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `pieces` | `readonly ModularPick[]` | `[]` | — | — | — | The pieces, each drawn by weight; empty: nothing stands here (a group with no main piece places nothing). |
| `width` | `number` | `1` | ≥ 0.001 | `m` | — | Its footprint across the way it faces. |
| `depth` | `number` | `0.5` | ≥ 0.001 | `m` | — | Its footprint along the way it faces. |
| `height` | `number` | `1` | ≥ 0 | `m` | — | Its height: it stands under a window only if no taller than the sill. |

```rust
/// One piece of a furnishing group: its kinds by weight and its `width` × `depth` footprint on the floor (`depth` along the way it faces).
pub struct BuildingFurniture {
    /// The pieces, each drawn by weight; empty: nothing stands here (a group with no main piece places nothing).
    pub pieces: List<ModularPick>,
    /// Its footprint across the way it faces.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub width: f64,
    /// Its footprint along the way it faces.
    #[og::default(0.5)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub depth: f64,
    /// Its height: it stands under a window only if no taller than the sill.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f64,
}
```

<sub>Module `procgen` line 2971</sub>
