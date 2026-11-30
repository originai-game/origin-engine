<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingRoom"></a>

### `BuildingRoom` (struct)

A room of a storey.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `storey` | `number` | `0` | — | — | — | Its storey, from 0. |
| `room` | `number` | `0` | — | — | — | Its index in BuildingInterior.rooms. |
| `role` | `BuildingRole` | `"hall"` | — | — | — | What it is for, read from the storey's plan. |
| `floor` | `number` | `0` | — | `m` | — | Its floor's height. |
| `polygon` | `readonly Vector2[]` | `[]` | — | — | — | Its floor's corners in x and z (a Vector2's y is z), counter-clockwise seen from above. |

```rust
/// A room of a storey.
pub struct BuildingRoom {
    /// Its storey, from 0.
    pub storey: u32,
    /// Its index in BuildingInterior.rooms.
    pub room: u32,
    /// What it is for, read from the storey's plan.
    pub role: BuildingRole,
    /// Its floor's height.
    #[og::unit(m)]
    pub floor: f64,
    /// Its floor's corners in x and z (a Vector2's y is z), counter-clockwise seen from above.
    pub polygon: List<Vector2>,
}
```

<sub>Module `procgen` line 3151</sub>
