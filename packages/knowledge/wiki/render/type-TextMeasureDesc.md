<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-TextMeasureDesc"></a>

### `TextMeasureDesc` (desc struct)

Text to measure with og.render.measureText, laid out as og.render.text lays it out.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `font` | `Font \| null` | `null` | — | — | — | The font from og.load.font. |
| `text` | `string` | `""` | — | — | — | The text; `\n` starts a new line. |
| `size` | `number` | `1` | ≥ 0 | — | — | The em size in world units. |

```rust
/// Text to measure with og.render.measureText, laid out as og.render.text lays it out.
#[og::desc]
pub struct TextMeasureDesc {
    /// The font from og.load.font.
    pub font: Option<Font>,
    /// The text; `\n` starts a new line.
    pub text: String,
    /// The em size in world units.
    #[og::default(1)]
    #[og::min(0)]
    pub size: f32,
}
```

<sub>Module `render` line 2828</sub>
