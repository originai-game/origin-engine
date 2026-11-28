<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-Capture"></a>

### `Capture` (struct)

A captured frame.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | The tick the frame shows. |
| `width` | `number` | `0` | — | — | — | Width in pixels. |
| `height` | `number` | `0` | — | — | — | Height in pixels. |
| `scale` | `number` | `1` | — | — | — | The PNG's pixels per CSS pixel of the play surface: a point of pick or touch_move_to is (x / scale, y / scale) of the image's pixel, offset by region's corner. |
| `region` | `ScreenBox \| null` | `null` | — | — | — | The box of the play surface the PNG shows (CSS px); null for the whole frame. |
| `png` | `string` | `""` | — | — | — | The PNG, base64. |

```rust
/// A captured frame.
pub struct Capture {
    /// The tick the frame shows.
    pub tick: u32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The PNG's pixels per CSS pixel of the play surface: a point of pick or touch_move_to is (x / scale, y / scale) of the image's pixel, offset by region's corner.
    #[og::default(1)]
    pub scale: f32,
    /// The box of the play surface the PNG shows (CSS px); null for the whole frame.
    pub region: Option<ScreenBox>,
    /// The PNG, base64.
    pub png: String,
}
```

<sub>Module `probe` line 251</sub>
