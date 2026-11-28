<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="type-CameraGateFit"></a>

### `CameraGateFit` (enum)

Fit a sensor to a target aspect without stretching pixels.

A string: one of the variants below. The zero value is `"vertical"`.

| Variant | Doc |
|---|---|
| `"vertical"` | Keep sensor height; width follows the target aspect. |
| `"horizontal"` | Keep sensor width; height follows the target aspect. |
| `"fill"` | Crop to fill: use the smaller fitted height. |
| `"overscan"` | Show the whole gate: use the larger fitted height. |

```rust
/// Fit a sensor to a target aspect without stretching pixels.
pub enum CameraGateFit {
    /// Keep sensor height; width follows the target aspect.
    vertical,
    /// Keep sensor width; height follows the target aspect.
    horizontal,
    /// Crop to fill: use the smaller fitted height.
    fill,
    /// Show the whole gate: use the larger fitted height.
    overscan,
}
```

<sub>Module `camera` line 231</sub>
