<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-measureText"></a>

### `og.render.measureText`

The size text takes when og.render.text draws it, for centring, wrapping and layout.

```ts
og.render.measureText(world: World, desc?: TextMeasureDesc): Result<TextMetrics>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the font. |
| `desc` | `TextMeasureDesc` | yes | The font, text and size. |

**Returns** `Result<TextMetrics>`: Refused for a dead font.

Binding symbol `og_render_measure_text` · publish builds: kept

```rust
/// The size text takes when og.render.text draws it, for centring, wrapping and layout.
#[og::returns("Refused for a dead font.")]
pub fn measureText(
    /// The world whose renderer owns the font.
    world: World,
    /// The font, text and size.
    desc: TextMeasureDesc,
) -> Result<TextMetrics> {
}
```

<sub>Module `render` line 3207</sub>
