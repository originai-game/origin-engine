<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`path`](../path.md) · [index](../index.md)

<a id="type-PathSample"></a>

### `PathSample` (struct)

A point of a path.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where it is. |
| `tangent` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | The unit direction of travel. |
| `up` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | A unit up perpendicular to the tangent: world +Y made perpendicular (world +Z where the path runs straight up or down). |

```rust
/// A point of a path.
pub struct PathSample {
    /// Where it is.
    #[og::unit(m)]
    pub position: Vector3,
    /// The unit direction of travel.
    pub tangent: Vector3,
    /// A unit up perpendicular to the tangent: world +Y made perpendicular (world +Z where the path runs straight up or down).
    pub up: Vector3,
}
```

<sub>Module `path` line 43</sub>
