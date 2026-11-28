<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-DofQuality"></a>

### `DofQuality` (enum)

How many taps depth of field gathers per pixel.

A string: one of the variants below. The zero value is `"low"`.

| Variant | Doc |
|---|---|
| `"low"` | 16 taps at half resolution. |
| `"high"` | 48 taps at half resolution: rounder, smoother bokeh. |

```rust
/// How many taps depth of field gathers per pixel.
pub enum DofQuality {
    /// 16 taps at half resolution.
    low,
    /// 48 taps at half resolution: rounder, smoother bokeh.
    high,
}
```

<sub>Module `render` line 1271</sub>
