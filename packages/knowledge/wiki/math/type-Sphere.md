<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`math`](../math.md) · [index](../index.md)

<a id="type-Sphere"></a>

### `Sphere` (struct)

A sphere, as three.js Sphere. A negative radius is empty.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `center` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | The centre. |
| `radius` | `number` | `0` | — | `m` | — | The radius. |

```rust
/// A sphere, as three.js Sphere. A negative radius is empty.
pub struct Sphere {
    /// The centre.
    pub center: Vector3,
    /// The radius.
    #[og::unit(m)]
    pub radius: f32,
}
```

<sub>Module `math` line 68</sub>
