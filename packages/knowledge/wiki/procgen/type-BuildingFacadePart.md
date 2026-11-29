<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingFacadePart"></a>

### `BuildingFacadePart` (struct)

One part of a facade's split along a wall.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `size` | `BuildingSize` | `"abs"` | — | — | — | How it takes its length. |
| `length` | `number` | `1` | ≥ 0.001 | `m` | — | Its length. |
| `opening` | `number \| null` | `null` | — | — | — | The opening at its middle, its index in BuildingDesc.openings. |

```rust
/// One part of a facade's split along a wall.
pub struct BuildingFacadePart {
    /// How it takes its length.
    pub size: BuildingSize,
    /// Its length.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub length: f64,
    /// The opening at its middle, its index in BuildingDesc.openings.
    pub opening: Option<u32>,
}
```

<sub>Module `procgen` line 2187</sub>
