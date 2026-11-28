<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`world`](../world.md) · [index](../index.md)

<a id="type-Neighbour"></a>

### `Neighbour` (struct)

One entity a spatial query found.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The entity. |
| `distance` | `number` | `0` | — | `m` | — | Its distance from the query's centre. |

```rust
/// One entity a spatial query found.
pub struct Neighbour {
    /// The entity.
    pub entity: Entity,
    /// Its distance from the query's centre.
    #[og::unit(m)]
    pub distance: f64,
}
```

<sub>Module `world` line 255</sub>
