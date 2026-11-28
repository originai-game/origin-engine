<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`art`](../art.md) · [index](../index.md)

<a id="record-ArtTexels"></a>

### `og.ArtTexels` (resource)

The style's texel density on 3D surfaces: one density for the whole world, so no model is sharper or blurrier than its neighbours, the largest texture, and how textures are filtered and mipped. Every field is no constraint at its zero value.

Token `og.ArtTexels`, registered under the schema name `og.ArtTexels`; its value type is `ArtTexels`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `density` | `number` | `0` | 0 … 16384 | — | — | Texels per metre on the surfaces of 3D models (a 2 m character at 64 texels per metre takes a 128-texel-tall texture); 0 is no constraint. |
| `maxSize` | `number` | `0` | 0 … 16384 | — | — | The longest side of any texture of the style, in texels (256 for low-resolution 3D); 0 is no limit. |
| `filter` | `ArtFilter` | `"any"` | — | — | — | How the style's textures are sampled: any (no constraint), nearest or linear. |
| `mips` | `ArtMips` | `"any"` | — | — | — | Their mip maps: any (no constraint), full or none. |

```rust
/// The style's texel density on 3D surfaces: one density for the whole world, so no model is sharper or blurrier than its neighbours, the largest texture, and how textures are filtered and mipped. Every field is no constraint at its zero value.
#[og::resource]
pub struct ArtTexels {
    /// Texels per metre on the surfaces of 3D models (a 2 m character at 64 texels per metre takes a 128-texel-tall texture); 0 is no constraint.
    #[og::min(0)]
    #[og::max(16384)]
    pub density: f32,
    /// The longest side of any texture of the style, in texels (256 for low-resolution 3D); 0 is no limit.
    #[og::min(0)]
    #[og::max(16384)]
    pub maxSize: u32,
    /// How the style's textures are sampled: any (no constraint), nearest or linear.
    pub filter: ArtFilter,
    /// Their mip maps: any (no constraint), full or none.
    pub mips: ArtMips,
}
```

<sub>Module `art` line 154</sub>
