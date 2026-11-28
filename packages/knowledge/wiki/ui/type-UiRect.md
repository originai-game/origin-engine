<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiRect"></a>

### `UiRect` (struct)

A rectangle of the play surface.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `x` | `number` | `0` | — | `cssPx` | — | Its left edge. |
| `y` | `number` | `0` | — | `cssPx` | — | Its top edge. |
| `width` | `number` | `0` | — | `cssPx` | — | Its width. |
| `height` | `number` | `0` | — | `cssPx` | — | Its height. |

```rust
/// A rectangle of the play surface.
pub struct UiRect {
    /// Its left edge.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Its top edge.
    #[og::unit(cssPx)]
    pub y: f32,
    /// Its width.
    #[og::unit(cssPx)]
    pub width: f32,
    /// Its height.
    #[og::unit(cssPx)]
    pub height: f32,
}
```

<sub>Module `ui` line 299</sub>
