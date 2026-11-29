<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeUiFill"></a>

### `NativeUiFill` (struct)

A drawn solid or image fill, in CSS pixels and linear RGBA.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `rect` | `readonly number[]` | `[]` | — | — | — | Fill x, y, width and height in CSS pixels. |
| `color` | `readonly number[]` | `[]` | — | — | — | Linear red, green, blue and alpha. |

```rust
/// A drawn solid or image fill, in CSS pixels and linear RGBA.
pub struct NativeUiFill {
    /// Fill x, y, width and height in CSS pixels.
    pub rect: List<f32>,
    /// Linear red, green, blue and alpha.
    pub color: List<f32>,
}
```

<sub>Module `nativehost` line 220</sub>
