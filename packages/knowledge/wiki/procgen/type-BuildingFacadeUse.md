<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingFacadeUse"></a>

### `BuildingFacadeUse` (struct)

Where a facade goes. Each wall takes the last use naming its storey and side.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `facade` | `number` | `0` | — | — | — | The facade, its index in BuildingDesc.facades. |
| `from` | `number` | `0` | — | — | — | The first storey, from 0. |
| `to` | `number` | `4294967295` | — | — | — | The last storey. |
| `sides` | `BuildingSides` | `"all"` | — | — | — | Which walls. |

```rust
/// Where a facade goes. Each wall takes the last use naming its storey and side.
pub struct BuildingFacadeUse {
    /// The facade, its index in BuildingDesc.facades.
    pub facade: u32,
    /// The first storey, from 0.
    pub from: u32,
    /// The last storey.
    #[og::default(4294967295)]
    pub to: u32,
    /// Which walls.
    pub sides: BuildingSides,
}
```

<sub>Module `procgen` line 2715</sub>
