<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-ImageKind"></a>

### `ImageKind` (enum)

How an uncooked image's texels are read, as a cooked texture's `kind`.

A string: one of the variants below. The zero value is `"color"`.

| Variant | Doc |
|---|---|
| `"color"` | sRGB colour (albedo, UI art), sampled linear. |
| `"linear"` | Data stored linearly (masks, roughness). |
| `"pixel"` | sRGB colour sampled nearest (pixel art). |

```rust
/// How an uncooked image's texels are read, as a cooked texture's `kind`.
pub enum ImageKind {
    /// sRGB colour (albedo, UI art), sampled linear.
    color,
    /// Data stored linearly (masks, roughness).
    linear,
    /// sRGB colour sampled nearest (pixel art).
    pixel,
}
```

<sub>Module `load` line 775</sub>
