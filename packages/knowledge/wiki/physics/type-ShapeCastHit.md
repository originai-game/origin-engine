<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-ShapeCastHit"></a>

### `ShapeCastHit` (struct)

A collider a swept shape meets.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The collider's entity. |
| `body` | `Entity` | `0` | — | — | — | The body the collider belongs to: its own entity, or for a compound child collider the ancestor body it is part of. |
| `distance` | `number` | `0` | — | `m` | — | How far the shape travelled before touching. |
| `point` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | The contact point on the hit collider, in world space. |
| `normal` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | The hit collider's surface normal there, in world space. |

```rust
/// A collider a swept shape meets.
pub struct ShapeCastHit {
    /// The collider's entity.
    pub entity: Entity,
    /// The body the collider belongs to: its own entity, or for a compound child collider the ancestor body it is part of.
    pub body: Entity,
    /// How far the shape travelled before touching.
    #[og::unit(m)]
    pub distance: f32,
    /// The contact point on the hit collider, in world space.
    pub point: Vector3,
    /// The hit collider's surface normal there, in world space.
    pub normal: Vector3,
}
```

<sub>Module `physics` line 2545</sub>
