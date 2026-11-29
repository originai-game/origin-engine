<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-MarksDesc"></a>

### `MarksDesc` (desc struct)

What marks draws: the capture's size and fit, which kinds it marks and how many.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `0` | — | — | — | Width in pixels; 0 is the render target's. |
| `height` | `number` | `0` | — | — | — | Height in pixels; 0 is the render target's. |
| `fit` | `number` | `1280` | — | — | — | The longest side the PNG may have; 0 keeps the rendered size. |
| `ui` | `boolean` | `true` | — | — | — | Mark the UI elements. |
| `entities` | `boolean` | `true` | — | — | — | Mark the scene entities. |
| `max` | `number` | `64` | — | — | — | The most marks drawn; the rest are counted in omitted. |

```rust
/// What marks draws: the capture's size and fit, which kinds it marks and how many.
#[og::desc]
pub struct MarksDesc {
    /// Width in pixels; 0 is the render target's.
    pub width: u32,
    /// Height in pixels; 0 is the render target's.
    pub height: u32,
    /// The longest side the PNG may have; 0 keeps the rendered size.
    #[og::default(1280)]
    pub fit: u32,
    /// Mark the UI elements.
    #[og::default(true)]
    pub ui: bool,
    /// Mark the scene entities.
    #[og::default(true)]
    pub entities: bool,
    /// The most marks drawn; the rest are counted in omitted.
    #[og::default(64)]
    pub max: u32,
}
```

<sub>Module `probe` line 503</sub>
