<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`art`](../art.md) · [index](../index.md)

<a id="type-ArtMips"></a>

### `ArtMips` (enum)

The mip maps of the style's textures (ArtTexels.mips).

A string: one of the variants below. The zero value is `"any"`.

| Variant | Doc |
|---|---|
| `"any"` | No constraint: each texture's own import settings. |
| `"full"` | A full mip chain: no shimmer in the distance. |
| `"none"` | The base level only: texels stay as crisp far away as near, as on early 3D hardware. |

```rust
/// The mip maps of the style's textures (ArtTexels.mips).
pub enum ArtMips {
    /// No constraint: each texture's own import settings.
    any,
    /// A full mip chain: no shimmer in the distance.
    full,
    /// The base level only: texels stay as crisp far away as near, as on early 3D hardware.
    none,
}
```

<sub>Module `art` line 35</sub>
