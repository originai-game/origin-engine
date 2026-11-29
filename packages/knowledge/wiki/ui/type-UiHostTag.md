<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiHostTag"></a>

### `UiHostTag` (enum)

A retained UI node kind.

A string: one of the variants below. The zero value is `"view"`.

| Variant | Doc |
|---|---|
| `"view"` | A layout box. |
| `"text"` | A paragraph. |
| `"image"` | An image. |
| `"scroll"` | A scroll container. |
| `"input"` | A text field. |
| `"icon"` | An icon. |
| `"line"` | A line. |
| `"particles"` | A particle surface. |

```rust
/// A retained UI node kind.
pub enum UiHostTag {
    /// A layout box.
    view,
    /// A paragraph.
    text,
    /// An image.
    image,
    /// A scroll container.
    scroll,
    /// A text field.
    input,
    /// An icon.
    icon,
    /// A line.
    line,
    /// A particle surface.
    particles,
}
```

<sub>Module `ui` line 701</sub>
