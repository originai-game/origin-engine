<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-AoResolution"></a>

### `AoResolution` (enum)

The resolution ambient occlusion is searched at.

A string: one of the variants below. The zero value is `"full"`.

| Variant | Doc |
|---|---|
| `"full"` | Every pixel searched, then a 4x4 depth-aware blur. |
| `"half"` | Every second pixel in x and y searched (a quarter of the work) and blurred at that resolution, then brought to full resolution by a depth-aware upsample: softer contacts and thin creases, a fraction of the GPU time. |

```rust
/// The resolution ambient occlusion is searched at.
pub enum AoResolution {
    /// Every pixel searched, then a 4x4 depth-aware blur.
    full,
    /// Every second pixel in x and y searched (a quarter of the work) and blurred at that resolution, then brought to full resolution by a depth-aware upsample: softer contacts and thin creases, a fraction of the GPU time.
    half,
}
```

<sub>Module `render` line 1259</sub>
