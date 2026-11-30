<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlantMeshLevel"></a>

### `PlantMeshLevel` (struct)

One coarser level of a generated plant: fewer limbs and fewer, larger leaves.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `wood` | `PlantMeshPart` | — | — | — | — | Trunk and branch geometry. |
| `leaves` | `PlantMeshPart \| null` | `null` | — | — | — | Leaves and flowers geometry, or null if none grew. |

```rust
/// One coarser level of a generated plant: fewer limbs and fewer, larger leaves.
pub struct PlantMeshLevel {
    /// Trunk and branch geometry.
    pub wood: PlantMeshPart,
    /// Leaves and flowers geometry, or null if none grew.
    pub leaves: Option<PlantMeshPart>,
}
```

<sub>Module `procgen` line 3641</sub>
