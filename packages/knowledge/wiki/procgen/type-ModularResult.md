<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-ModularResult"></a>

### `ModularResult` (struct)

What og.procgen.modular made.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `pieces` | `readonly ModularPiece[]` | `[]` | — | — | — | The pieces, level by level: each cell's floor, ceiling, walls and thresholds, then the corners. |
| `parts` | `readonly BuildingPart[]` | `[]` | — | — | — | The shell's meshes by label, in label order (empty without a shell). |
| `collision` | `BuildingShape` | — | — | — | — | The shell's solid surfaces (a static mesh collider). |
| `walkable` | `BuildingShape` | — | — | — | — | The shell's floors and treads (a navmesh bake's input). |

```rust
/// What og.procgen.modular made.
pub struct ModularResult {
    /// The pieces, level by level: each cell's floor, ceiling, walls and thresholds, then the corners.
    pub pieces: List<ModularPiece>,
    /// The shell's meshes by label, in label order (empty without a shell).
    pub parts: List<BuildingPart>,
    /// The shell's solid surfaces (a static mesh collider).
    pub collision: BuildingShape,
    /// The shell's floors and treads (a navmesh bake's input).
    pub walkable: BuildingShape,
}
```

<sub>Module `procgen` line 3140</sub>
