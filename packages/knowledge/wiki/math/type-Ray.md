<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`math`](../math.md) · [index](../index.md)

<a id="type-Ray"></a>

### `Ray` (struct)

A ray, as three.js Ray.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `origin` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Where the ray starts. |
| `direction` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | The unit direction the ray points in. |

```rust
/// A ray, as three.js Ray.
pub struct Ray {
    /// Where the ray starts.
    pub origin: Vector3,
    /// The unit direction the ray points in.
    pub direction: Vector3,
}
```

<sub>Module `math` line 52</sub>
