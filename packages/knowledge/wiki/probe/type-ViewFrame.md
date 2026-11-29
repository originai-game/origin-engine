<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ViewFrame"></a>

### `ViewFrame` (struct)

One viewpoint's frame of captureViews.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `view` | `number` | `0` | — | — | — | Its index in the views asked. |
| `width` | `number` | `0` | — | — | — | Width in pixels. |
| `height` | `number` | `0` | — | — | — | Height in pixels. |
| `scale` | `number` | `0` | — | — | — | As Capture.scale. |
| `png` | `string` | `""` | — | — | — | The PNG, base64. |

```rust
/// One viewpoint's frame of captureViews.
pub struct ViewFrame {
    /// Its index in the views asked.
    pub view: u32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// As Capture.scale.
    pub scale: f32,
    /// The PNG, base64.
    pub png: String,
}
```

<sub>Module `probe` line 436</sub>
