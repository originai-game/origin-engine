<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingPart"></a>

### `BuildingPart` (struct)

One label's triangles: wall, interior, reveal, floor, ceiling, terrace, foundation, roof, gable, eave, fascia, coping, stairs, rail, steps, frame, glass, sill, lintel, canopy, quoin, or a course's own label (a leaf is BuildingResult.leaves').

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `label` | `string` | `""` | — | — | — | The label. |
| `mesh` | `SplineMesh` | — | — | — | — | Its triangles, uvs in metres. |

```rust
/// One label's triangles: wall, interior, reveal, floor, ceiling, terrace, foundation, roof, gable, eave, fascia, coping, stairs, rail, steps, frame, glass, sill, lintel, canopy, quoin, or a course's own label (a leaf is BuildingResult.leaves').
pub struct BuildingPart {
    /// The label.
    pub label: String,
    /// Its triangles, uvs in metres.
    pub mesh: SplineMesh,
}
```

<sub>Module `procgen` line 3113</sub>
