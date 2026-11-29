<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainDetailStage"></a>

### `TerrainDetailStage` (union)

One step of a terrain's detail level, run on every tile in the order the stages list them. Each reaches a bounded distance, so a tile computes its edge as its neighbour does.

Tagged by `kind`.

| Case | Payload | Doc |
|---|---|---|
| `kind: "erosion"` | [`FluvialErosionDesc`](../procgen/type-FluvialErosionDesc.md#type-FluvialErosionDesc) | Fluvial erosion over the macro drainage: each fine sample's drainage area is the macro flow's under it (the macro level lists a flow step), its fall routed on blocks of the lattice, so channels deepen where the macro rivers run and no block edge gathers water. |
| `kind: "thermal"` | [`ThermalErosionDesc`](../procgen/type-ThermalErosionDesc.md#type-ThermalErosionDesc) | Thermal erosion down the talus slope. |
| `kind: "terraces"` | [`TerracesDesc`](../procgen/type-TerracesDesc.md#type-TerracesDesc) | Terraces. |
| `kind: "shore"` | [`ShoreDesc`](../procgen/type-ShoreDesc.md#type-ShoreDesc) | The shore around the sea level. |
| `kind: "clamp"` | [`ClampDesc`](../procgen/type-ClampDesc.md#type-ClampDesc) | The heights limited to a range. |
| `kind: "materials"` | [`MaterialsDesc`](../procgen/type-MaterialsDesc.md#type-MaterialsDesc) | The materials' control map over the tile's heights; flow, wetness and moisture read the macro flow (moisture's `scale` in macro samples) and water the distance to the macro water. |

```rust
/// One step of a terrain's detail level, run on every tile in the order the stages list them. Each reaches a bounded distance, so a tile computes its edge as its neighbour does.
#[og::union(tag = "kind")]
pub enum TerrainDetailStage {
    /// Fluvial erosion over the macro drainage: each fine sample's drainage area is the macro flow's under it (the macro level lists a flow step), its fall routed on blocks of the lattice, so channels deepen where the macro rivers run and no block edge gathers water.
    erosion(FluvialErosionDesc),
    /// Thermal erosion down the talus slope.
    thermal(ThermalErosionDesc),
    /// Terraces.
    terraces(TerracesDesc),
    /// The shore around the sea level.
    shore(ShoreDesc),
    /// The heights limited to a range.
    clamp(ClampDesc),
    /// The materials' control map over the tile's heights; flow, wetness and moisture read the macro flow (moisture's `scale` in macro samples) and water the distance to the macro water.
    materials(MaterialsDesc),
}
```

<sub>Module `procgen` line 1846</sub>
