<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-GraphBlend2d"></a>

### `GraphBlend2d` (struct)

Freeform Cartesian gradient-band interpolation.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `x` | `string` | `""` | — | — | — | Declared x parameter name. |
| `y` | `string` | `""` | — | — | — | Declared y parameter name. |
| `children` | `readonly GraphPoint[]` | `[]` | — | — | — | At least one child. |

```rust
/// Freeform Cartesian gradient-band interpolation.
pub struct GraphBlend2d {
    /// Declared x parameter name.
    pub x: String,
    /// Declared y parameter name.
    pub y: String,
    /// At least one child.
    pub children: List<GraphPoint>,
}
```

<sub>Module `anim` line 834</sub>
