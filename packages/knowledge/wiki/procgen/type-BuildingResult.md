<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingResult"></a>

### `BuildingResult` (struct)

What og.procgen.building made.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `parts` | `readonly BuildingPart[]` | `[]` | — | — | — | One mesh per label, in label order. |
| `collision` | `BuildingShape` | — | — | — | — | Every solid surface: walls, floors, roof, stairs (a static mesh collider). |
| `walkable` | `BuildingShape` | — | — | — | — | Every surface a character stands on: floors, terraces, thresholds, treads, steps (a navmesh bake's input). |
| `pieces` | `readonly BuildingPiece[]` | `[]` | — | — | — | The pieces to place: in the outer openings and at corners, then in the inner doors, then the furnishings (each group's main piece, then its satellites). |
| `rooms` | `readonly BuildingRoom[]` | `[]` | — | — | — | Every storey's rooms. |
| `doors` | `readonly BuildingDoor[]` | `[]` | — | — | — | Outer doors and the doors between rooms; every room reaches every other on its storey. |
| `leaves` | `readonly BuildingLeaf[]` | `[]` | — | — | — | The door leaves its outer and inner doors' dressings fill. |
| `floor` | `number` | `0` | — | `m` | — | The ground floor's height. |
| `top` | `number` | `0` | — | `m` | — | The top of the walls, where the roof starts. |

```rust
/// What og.procgen.building made.
pub struct BuildingResult {
    /// One mesh per label, in label order.
    pub parts: List<BuildingPart>,
    /// Every solid surface: walls, floors, roof, stairs (a static mesh collider).
    pub collision: BuildingShape,
    /// Every surface a character stands on: floors, terraces, thresholds, treads, steps (a navmesh bake's input).
    pub walkable: BuildingShape,
    /// The pieces to place: in the outer openings and at corners, then in the inner doors, then the furnishings (each group's main piece, then its satellites).
    pub pieces: List<BuildingPiece>,
    /// Every storey's rooms.
    pub rooms: List<BuildingRoom>,
    /// Outer doors and the doors between rooms; every room reaches every other on its storey.
    pub doors: List<BuildingDoor>,
    /// The door leaves its outer and inner doors' dressings fill.
    pub leaves: List<BuildingLeaf>,
    /// The ground floor's height.
    #[og::unit(m)]
    pub floor: f64,
    /// The top of the walls, where the roof starts.
    #[og::unit(m)]
    pub top: f64,
}
```

<sub>Module `procgen` line 3204</sub>
