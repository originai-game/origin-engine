<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainSettlement"></a>

### `TerrainSettlement` (struct)

What a terrain's roads and plots stages laid, as a cooked `file.terrain` keeps it beside its heights: the shape a building or scatter asset that names the terrain by content ref reads. Terrain-local metres: x and z about the terrain's centre (its entity's origin, the og.Terrain's frame), y the height as the terrain draws it; the terrain's entity's og.Transform places them in the world.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `size` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | — | The terrain's extent along x and z, centred on its entity. |
| `sea` | `number \| null` | `null` | — | `m` | — | The terrain's sea level, when it has one. |
| `sites` | `readonly TerrainSite[]` | `[]` | — | — | — | The sites its roads stages chose, in stage order. |
| `plots` | `readonly TerrainPlot[]` | `[]` | — | — | — | The plots its plots stages laid. |
| `roads` | `readonly TerrainRoad[]` | `[]` | — | — | — | The roads its roads stages laid, in stage order. |

```rust
/// What a terrain's roads and plots stages laid, as a cooked `file.terrain` keeps it beside its heights: the shape a building or scatter asset that names the terrain by content ref reads. Terrain-local metres: x and z about the terrain's centre (its entity's origin, the og.Terrain's frame), y the height as the terrain draws it; the terrain's entity's og.Transform places them in the world.
pub struct TerrainSettlement {
    /// The terrain's extent along x and z, centred on its entity.
    #[og::unit(m)]
    pub size: Vector2,
    /// The terrain's sea level, when it has one.
    #[og::unit(m)]
    pub sea: Option<f32>,
    /// The sites its roads stages chose, in stage order.
    pub sites: List<TerrainSite>,
    /// The plots its plots stages laid.
    pub plots: List<TerrainPlot>,
    /// The roads its roads stages laid, in stage order.
    pub roads: List<TerrainRoad>,
}
```

<sub>Module `procgen` line 2015</sub>
