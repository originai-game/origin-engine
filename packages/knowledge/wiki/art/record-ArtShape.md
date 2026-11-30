<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`art`](../art.md) · [index](../index.md)

<a id="record-ArtShape"></a>

### `og.ArtShape` (resource)

The style's shape language for 3D models: triangle budgets, how faces are shaded, bevelled edges, a voxel grid and the smallest feature a silhouette keeps. Every field is no constraint at its zero value (normalAngle matters only with normals angle).

Token `og.ArtShape`, registered under the schema name `og.ArtShape`; its value type is `ArtShape`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `propFaces` | `number` | `0` | ≥ 0 | — | — | The most triangles one prop may have (50 to 500 for faceted low poly); 0 is no budget. An effect's mesh (`conform effect` in its import settings, as og add asset --to writes for Effekseer effects) has none. |
| `characterFaces` | `number` | `0` | ≥ 0 | — | — | The most triangles one character may have; 0 is no budget. |
| `normals` | `ArtNormals` | `"any"` | — | — | — | How models are shaded across their faces: any (no constraint), smooth, flat, or angle (split past normalAngle). |
| `normalAngle` | `number` | `30` | 0 … 180 | `deg` | — | With normals angle: the angle between two faces past which their edge is shaded hard. |
| `bevel` | `number` | `0` | ≥ 0 | `m` | — | Hard edges rounded by a chamfer of this radius (clay, toys, diorama pieces); 0 is none. |
| `facetAngle` | `number` | `0` | 0 … 90 | `deg` | — | With normals flat: neighbouring faces within this angle of their facet's normal shade as one facet, one normal and one baked colour, so a gently curved ground is a few broad planes, not a pattern of triangles. 0 is every triangle its own facet. |
| `voxel` | `number` | `0` | ≥ 0 | `m` | — | Models built of cubes of this edge (voxel worlds); 0 is no voxel grid. |
| `silhouette` | `number` | `0` | ≥ 0 | `m` | — | The thinnest feature a model's silhouette keeps at the style's scale: thinner detail does not read and is left out; 0 is no constraint. |

```rust
/// The style's shape language for 3D models: triangle budgets, how faces are shaded, bevelled edges, a voxel grid and the smallest feature a silhouette keeps. Every field is no constraint at its zero value (normalAngle matters only with normals angle).
#[og::resource]
pub struct ArtShape {
    /// The most triangles one prop may have (50 to 500 for faceted low poly); 0 is no budget. An effect's mesh (`conform effect` in its import settings, as og add asset --to writes for Effekseer effects) has none.
    #[og::min(0)]
    pub propFaces: u32,
    /// The most triangles one character may have; 0 is no budget.
    #[og::min(0)]
    pub characterFaces: u32,
    /// How models are shaded across their faces: any (no constraint), smooth, flat, or angle (split past normalAngle).
    pub normals: ArtNormals,
    /// With normals angle: the angle between two faces past which their edge is shaded hard.
    #[og::default(30)]
    #[og::min(0)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub normalAngle: f32,
    /// Hard edges rounded by a chamfer of this radius (clay, toys, diorama pieces); 0 is none.
    #[og::min(0)]
    #[og::unit(m)]
    pub bevel: f32,
    /// With normals flat: neighbouring faces within this angle of their facet's normal shade as one facet, one normal and one baked colour, so a gently curved ground is a few broad planes, not a pattern of triangles. 0 is every triangle its own facet.
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub facetAngle: f32,
    /// Models built of cubes of this edge (voxel worlds); 0 is no voxel grid.
    #[og::min(0)]
    #[og::unit(m)]
    pub voxel: f32,
    /// The thinnest feature a model's silhouette keeps at the style's scale: thinner detail does not read and is left out; 0 is no constraint.
    #[og::min(0)]
    #[og::unit(m)]
    pub silhouette: f32,
}
```

<sub>Module `art` line 171</sub>
