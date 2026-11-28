<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`math`](../math.md) · [index](../index.md)

<a id="type-Frustum"></a>

### `Frustum` (struct)

A view volume, as three.js Frustum: six planes whose normals point inwards (right, left, bottom, top, far, near, three.js's order). frustum.fromCamera and frustum.fromProjectionMatrix make one.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `planes` | `readonly Plane[]` | `[]` | — | — | — | The six planes, normals inwards. |

```rust
/// A view volume, as three.js Frustum: six planes whose normals point inwards (right, left, bottom, top, far, near, three.js's order). frustum.fromCamera and frustum.fromProjectionMatrix make one.
pub struct Frustum {
    /// The six planes, normals inwards.
    pub planes: List<Plane>,
}
```

<sub>Module `math` line 86</sub>
