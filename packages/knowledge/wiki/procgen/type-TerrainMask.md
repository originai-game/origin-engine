<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainMask"></a>

### `TerrainMask` (union)

The noise source's macro shape.

Tagged by `kind`.

| Case | Payload | Doc |
|---|---|---|
| `kind: "island"` | [`IslandMaskDesc`](../procgen/type-IslandMaskDesc.md#type-IslandMaskDesc) | A radial coast: the land fades to the lowest height toward the terrain's edge. |
| `kind: "ridge"` | [`RidgeMaskDesc`](../procgen/type-RidgeMaskDesc.md#type-RidgeMaskDesc) | Ridged crests blended into the fbm. |

```rust
/// The noise source's macro shape.
#[og::union(tag = "kind")]
pub enum TerrainMask {
    /// A radial coast: the land fades to the lowest height toward the terrain's edge.
    island(IslandMaskDesc),
    /// Ridged crests blended into the fbm.
    ridge(RidgeMaskDesc),
}
```

<sub>Module `procgen` line 886</sub>
