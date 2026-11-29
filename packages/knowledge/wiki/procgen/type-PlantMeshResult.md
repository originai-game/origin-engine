<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlantMeshResult"></a>

### `PlantMeshResult` (struct)

Generated procedural plant meshes and statistics.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `wood` | `PlantMeshPart` | — | — | — | — | Trunk and branch geometry. |
| `leaves` | `PlantMeshPart \| null` | `null` | — | — | — | Leaves and flowers geometry, or null if none grew. |
| `branches` | `number` | `0` | — | — | — | Total branch count generated. |
| `leafCount` | `number` | `0` | — | — | — | Total leaf count generated. |
| `flowerCount` | `number` | `0` | — | — | — | Total flower count generated. |
| `levels` | `readonly PlantMeshLevel[]` | `[]` | — | — | — | Its coarser levels, finest first, as a file.model plant cooks them (every leaf as a kite, then far levels down to a few hundred triangles); draw each past the distance where its leaves cover a pixel. |

```rust
/// Generated procedural plant meshes and statistics.
pub struct PlantMeshResult {
    /// Trunk and branch geometry.
    pub wood: PlantMeshPart,
    /// Leaves and flowers geometry, or null if none grew.
    pub leaves: Option<PlantMeshPart>,
    /// Total branch count generated.
    pub branches: u32,
    /// Total leaf count generated.
    pub leafCount: u32,
    /// Total flower count generated.
    pub flowerCount: u32,
    /// Its coarser levels, finest first, as a file.model plant cooks them (every leaf as a kite, then far levels down to a few hundred triangles); draw each past the distance where its leaves cover a pixel.
    pub levels: List<PlantMeshLevel>,
}
```

<sub>Module `procgen` line 2750</sub>
