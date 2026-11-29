<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeUiViewport"></a>

### `NativeUiViewport` (struct)

UI-check viewport facts, in CSS pixels.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `0` | — | — | — | Viewport width in CSS pixels. |
| `height` | `number` | `0` | — | — | — | Viewport height in CSS pixels. |
| `dpr` | `number` | `0` | — | — | — | Device pixels per CSS pixel. |
| `safeArea` | `readonly number[]` | `[]` | — | — | — | Left, top, right, bottom. |
| `coarsePointer` | `boolean` | `false` | — | — | — | The primary pointer is coarse, such as a finger. |
| `highContrast` | `boolean` | `false` | — | — | — | The host prefers increased contrast. |
| `reducedMotion` | `boolean` | `false` | — | — | — | The active theme reduces motion. |
| `covered` | `readonly number[]` | `[]` | — | — | — | x, y, width, height. |
| `breakpoint` | `string` | `""` | — | — | — | The viewport's active named breakpoint. |

```rust
/// UI-check viewport facts, in CSS pixels.
pub struct NativeUiViewport {
    /// Viewport width in CSS pixels.
    pub width: f32,
    /// Viewport height in CSS pixels.
    pub height: f32,
    /// Device pixels per CSS pixel.
    pub dpr: f32,
    /// Left, top, right, bottom.
    pub safeArea: List<f32>,
    /// The primary pointer is coarse, such as a finger.
    pub coarsePointer: bool,
    /// The host prefers increased contrast.
    pub highContrast: bool,
    /// The active theme reduces motion.
    pub reducedMotion: bool,
    /// x, y, width, height.
    pub covered: List<f32>,
    /// The viewport's active named breakpoint.
    pub breakpoint: String,
}
```

<sub>Module `nativehost` line 90</sub>
