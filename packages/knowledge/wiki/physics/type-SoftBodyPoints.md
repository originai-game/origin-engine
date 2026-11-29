<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-SoftBodyPoints"></a>

### `SoftBodyPoints` (struct)

An og.SoftBody's surface after the last step.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `points` | `readonly Vector3[]` | `[]` | — | — | — | Its points, in world space. |
| `indices` | `readonly number[]` | `[]` | — | — | — | Its triangles, three indices into `points` each, wound outwards (2D: a fan over the ring). |

```rust
/// An og.SoftBody's surface after the last step.
pub struct SoftBodyPoints {
    /// Its points, in world space.
    pub points: List<Vector3>,
    /// Its triangles, three indices into `points` each, wound outwards (2D: a fan over the ring).
    pub indices: List<u32>,
}
```

<sub>Module `physics` line 2934</sub>
