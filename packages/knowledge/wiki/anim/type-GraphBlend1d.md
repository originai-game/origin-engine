<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-GraphBlend1d"></a>

### `GraphBlend1d` (struct)

Threshold interpolation, clamped at the ends.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `param` | `string` | `""` | — | — | — | Declared parameter name. |
| `children` | `readonly GraphThreshold[]` | `[]` | — | — | — | At least one child; forward motion references are allowed. |

```rust
/// Threshold interpolation, clamped at the ends.
pub struct GraphBlend1d {
    /// Declared parameter name.
    pub param: String,
    /// At least one child; forward motion references are allowed.
    pub children: List<GraphThreshold>,
}
```

<sub>Module `anim` line 826</sub>
