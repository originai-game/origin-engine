<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`math`](../math.md) · [index](../index.md)

<a id="type-Quaternion"></a>

### `Quaternion` (struct)

A unit quaternion rotation, as three.js Quaternion. The zero value is the identity.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `x` | `number` | `0` | — | — | — | The x component. |
| `y` | `number` | `0` | — | — | — | The y component. |
| `z` | `number` | `0` | — | — | — | The z component. |
| `w` | `number` | `1` | — | — | — | The w (scalar) component. |

```rust
/// A unit quaternion rotation, as three.js Quaternion. The zero value is the identity.
pub struct Quaternion {
    /// The x component.
    pub x: f32,
    /// The y component.
    pub y: f32,
    /// The z component.
    pub z: f32,
    /// The w (scalar) component.
    #[og::default(1)]
    pub w: f32,
}
```

<sub>Module `math` line 22</sub>
