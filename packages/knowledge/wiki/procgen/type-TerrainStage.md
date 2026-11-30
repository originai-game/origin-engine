<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainStage"></a>

### `TerrainStage` (union)

One step of a terrain, run in the order the stages list them; each reads the heights the step before it wrote.

Tagged by `kind`.

| Case | Payload | Doc |
|---|---|---|
| `kind: "erosion"` | [`FluvialErosionDesc`](../procgen/type-FluvialErosionDesc.md#type-FluvialErosionDesc) | Fluvial erosion by stream power over the whole terrain. |
| `kind: "thermal"` | [`ThermalErosionDesc`](../procgen/type-ThermalErosionDesc.md#type-ThermalErosionDesc) | Thermal erosion down the talus slope. |
| `kind: "terraces"` | [`TerracesDesc`](../procgen/type-TerracesDesc.md#type-TerracesDesc) | Terraces. |
| `kind: "shore"` | [`ShoreDesc`](../procgen/type-ShoreDesc.md#type-ShoreDesc) | The shore around the sea level. |
| `kind: "water"` | [`TerrainWaterDesc`](../procgen/type-TerrainWaterDesc.md#type-TerrainWaterDesc) | Lakes and rivers on the heights as they stand, their channels carved. At most one, after every stage that changes the ground but roads and plots, which may follow it: roads bridge or ford its rivers and treat its lakes as deep water, and plots keep clear of it. |
| `kind: "clamp"` | [`ClampDesc`](../procgen/type-ClampDesc.md#type-ClampDesc) | The heights limited to a range. |
| `kind: "channels"` | [`ChannelsDesc`](../procgen/type-ChannelsDesc.md#type-ChannelsDesc) | Authored channels. |
| `kind: "preserve"` | [`PreserveDesc`](../procgen/type-PreserveDesc.md#type-PreserveDesc) | Blends back toward the source. |
| `kind: "materials"` | [`MaterialsDesc`](../procgen/type-MaterialsDesc.md#type-MaterialsDesc) | The material control map over the final heights: listed after every stage that moves the ground (roads, plots and edits that move it included), so its slopes, heights and cuts are the ones drawn; what roads, plots and edits paint lies over it. |
| `kind: "roads"` | [`RoadsDesc`](../procgen/type-RoadsDesc.md#type-RoadsDesc) | Roads routed over the heights and conformed into them; a later stage that moves the ground carries their stations with it, except on bridges. |
| `kind: "plots"` | [`PlotsDesc`](../procgen/type-PlotsDesc.md#type-PlotsDesc) | Plots along the latest roads stage's roads, near its sites; their heights and slope are read from the final ground. |
| `kind: "edit"` | [`TerrainEditDesc`](../procgen/type-TerrainEditDesc.md#type-TerrainEditDesc) | An edit layer over everything before it; one that moves the ground is listed before the water stage, while paint, holes and fills may follow it. |
| `kind: "cliffs"` | [`CliffsDesc`](../procgen/type-CliffsDesc.md#type-CliffsDesc) | Cliffs: each steep band of the ground as it stands cut into a scarp, the ground stepped and a bedded rock face standing over the step, drawn with the terrain. After the corridors, before the materials. |

```rust
/// One step of a terrain, run in the order the stages list them; each reads the heights the step before it wrote.
#[og::union(tag = "kind")]
pub enum TerrainStage {
    /// Fluvial erosion by stream power over the whole terrain.
    erosion(FluvialErosionDesc),
    /// Thermal erosion down the talus slope.
    thermal(ThermalErosionDesc),
    /// Terraces.
    terraces(TerracesDesc),
    /// The shore around the sea level.
    shore(ShoreDesc),
    /// Lakes and rivers on the heights as they stand, their channels carved. At most one, after every stage that changes the ground but roads and plots, which may follow it: roads bridge or ford its rivers and treat its lakes as deep water, and plots keep clear of it.
    water(TerrainWaterDesc),
    /// The heights limited to a range.
    clamp(ClampDesc),
    /// Authored channels.
    channels(ChannelsDesc),
    /// Blends back toward the source.
    preserve(PreserveDesc),
    /// The material control map over the final heights: listed after every stage that moves the ground (roads, plots and edits that move it included), so its slopes, heights and cuts are the ones drawn; what roads, plots and edits paint lies over it.
    materials(MaterialsDesc),
    /// Roads routed over the heights and conformed into them; a later stage that moves the ground carries their stations with it, except on bridges.
    roads(RoadsDesc),
    /// Plots along the latest roads stage's roads, near its sites; their heights and slope are read from the final ground.
    plots(PlotsDesc),
    /// An edit layer over everything before it; one that moves the ground is listed before the water stage, while paint, holes and fills may follow it.
    edit(TerrainEditDesc),
    /// Cliffs: each steep band of the ground as it stands cut into a scarp, the ground stepped and a bedded rock face standing over the step, drawn with the terrain. After the corridors, before the materials.
    cliffs(CliffsDesc),
}
```

<sub>Module `procgen` line 1795</sub>
