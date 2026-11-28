<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-MarkerView"></a>

### `MarkerView` (struct)

Where a quest points: the marker og.story.mark set, else the current stage's first undone objective's `marker`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | An entity (0: none). |
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | A point. |

```rust
/// Where a quest points: the marker og.story.mark set, else the current stage's first undone objective's `marker`.
pub struct MarkerView {
    /// An entity (0: none).
    pub entity: Entity,
    /// A point.
    #[og::unit(m)]
    pub position: Vector3,
}
```

<sub>Module `story` line 385</sub>
