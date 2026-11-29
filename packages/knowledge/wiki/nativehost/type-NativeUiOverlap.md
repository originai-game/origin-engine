<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeUiOverlap"></a>

### `NativeUiOverlap` (struct)

An overlap observed by the renderer.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `path` | `string` | `""` | — | — | — | Path of the observed element. |
| `other` | `string` | `""` | — | — | — | Path of the overlapping element. |
| `rect` | `readonly number[]` | `[]` | — | — | — | Intersection x, y, width and height in CSS pixels. |
| `inFlow` | `boolean` | `false` | — | — | — | The overlapping elements participate in normal layout flow. |

```rust
/// An overlap observed by the renderer.
pub struct NativeUiOverlap {
    /// Path of the observed element.
    pub path: String,
    /// Path of the overlapping element.
    pub other: String,
    /// Intersection x, y, width and height in CSS pixels.
    pub rect: List<f32>,
    /// The overlapping elements participate in normal layout flow.
    pub inFlow: bool,
}
```

<sub>Module `nativehost` line 184</sub>
