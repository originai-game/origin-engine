<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`art`](../art.md) · [index](../index.md)

<a id="type-ArtNormals"></a>

### `ArtNormals` (enum)

How the style's models are shaded across their faces (ArtShape.normals).

A string: one of the variants below. The zero value is `"any"`.

| Variant | Doc |
|---|---|
| `"any"` | No constraint: each model's own normals. |
| `"smooth"` | Smooth: vertex normals averaged over the faces that share them, soft forms. |
| `"flat"` | Flat: one normal per face, every facet visible (faceted low poly, paper craft, voxels). |
| `"angle"` | Split where neighbouring faces meet at more than ArtShape.normalAngle: hard edges stay hard, curves stay smooth. |

```rust
/// How the style's models are shaded across their faces (ArtShape.normals).
pub enum ArtNormals {
    /// No constraint: each model's own normals.
    any,
    /// Smooth: vertex normals averaged over the faces that share them, soft forms.
    smooth,
    /// Flat: one normal per face, every facet visible (faceted low poly, paper craft, voxels).
    flat,
    /// Split where neighbouring faces meet at more than ArtShape.normalAngle: hard edges stay hard, curves stay smooth.
    angle,
}
```

<sub>Module `art` line 49</sub>
