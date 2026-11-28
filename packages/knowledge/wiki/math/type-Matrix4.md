<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`math`](../math.md) · [index](../index.md)

<a id="type-Matrix4"></a>

### `Matrix4` (struct)

A 4x4 matrix, as three.js Matrix4: sixteen elements in column-major order. The zero value is the identity.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `elements` | `[number, number, number, number, number, number, number, number, number, number, number, number, number, number, number, number]` | `[1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]` | — | — | — | The elements, column-major, as three.js Matrix4.elements. |

```rust
/// A 4x4 matrix, as three.js Matrix4: sixteen elements in column-major order. The zero value is the identity.
pub struct Matrix4 {
    /// The elements, column-major, as three.js Matrix4.elements.
    #[og::default(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)]
    pub elements: Array<f32, 16>,
}
```

<sub>Module `math` line 35</sub>
