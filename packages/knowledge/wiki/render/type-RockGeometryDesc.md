<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-RockGeometryDesc"></a>

### `RockGeometryDesc` (desc struct)

A rock as stone breaks, built by exact plane cuts (the fracture kernel's): a faceted ellipsoid blank cut to the anisotropic Voronoi cell of its centre (joints long across the bedding, short through it), flat beds top and bottom, stepped ledges notched out of its upper layers, chips of varied size off its edges, then tessellated linearly and roughened by noise squeezed across the bedding. Its facets shade sharp (normals split at `crease`). It rests at y 0 on its bottom bed, centred in x and z; uvs are a box projection in metres. The same desc gives the same bytes on every host.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `size` | `Vector3` | `{ x: 1, y: 0.7, z: 0.9 }` | — | `m` | — | The ellipsoid it is cut from: width, height and depth. |
| `seed` | `number` | `1` | — | — | — | Picks another rock of the same desc. |
| `facets` | `number` | `14` | ≤ 64 | — | — | Voronoi neighbours round its centre: the joint faces it may have. |
| `anisotropy` | `number` | `0.5` | 0 … 1 | — | — | How much shorter the Voronoi cells are through the bedding than across it: 0 isotropic, 0.8 slabby. |
| `dip` | `number` | `0.15` | — | `rad` | — | How far the bedding tilts against the blank's own axes: the rock rests on its bottom bed, so this leans its shape, joints and ledges against the level layers. |
| `strike` | `number` | `0` | — | `rad` | — | The azimuth the bedding dips toward. |
| `ledges` | `number` | `2` | ≤ 8 | — | — | Stepped ledges notched out of its upper layers. |
| `ledgeDepth` | `number` | `0.3` | 0 … 1 | — | — | How far the deepest ledge cuts in, as a share of its width. |
| `chips` | `number` | `10` | ≤ 64 | — | — | Chips taken off its edges and corners, their sizes over a power law. |
| `chipSize` | `number` | `0.18` | 0 … 1 | — | — | The largest chip, as a share of its least size. |
| `relief` | `number` | `0.025` | 0 … 1 | — | — | The bedding noise's height, as a share of its least size. |
| `detail` | `number` | `3` | ≤ 5 | — | — | Linear tessellation levels under the noise, four times the triangles each. |
| `crease` | `number` | `0.6` | 0 … 3.1416 | `rad` | — | Faces meeting at more than this shade apart. |
| `uvRepeat` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). |
| `physics` | `boolean` | `true` | — | — | — | Register it as a physics mesh too. |
| `dynamic` | `boolean` | `false` | — | — | — | Whether og.render.updateGeometry may rewrite it later. |

```rust
/// A rock as stone breaks, built by exact plane cuts (the fracture kernel's): a faceted ellipsoid blank cut to the anisotropic Voronoi cell of its centre (joints long across the bedding, short through it), flat beds top and bottom, stepped ledges notched out of its upper layers, chips of varied size off its edges, then tessellated linearly and roughened by noise squeezed across the bedding. Its facets shade sharp (normals split at `crease`). It rests at y 0 on its bottom bed, centred in x and z; uvs are a box projection in metres. The same desc gives the same bytes on every host.
#[og::desc]
pub struct RockGeometryDesc {
    /// The ellipsoid it is cut from: width, height and depth.
    #[og::default(1, 0.7, 0.9)]
    #[og::unit(m)]
    pub size: Vector3,
    /// Picks another rock of the same desc.
    #[og::default(1)]
    pub seed: u32,
    /// Voronoi neighbours round its centre: the joint faces it may have.
    #[og::default(14)]
    #[og::max(64)]
    pub facets: u32,
    /// How much shorter the Voronoi cells are through the bedding than across it: 0 isotropic, 0.8 slabby.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    pub anisotropy: f32,
    /// How far the bedding tilts against the blank's own axes: the rock rests on its bottom bed, so this leans its shape, joints and ledges against the level layers.
    #[og::default(0.15)]
    #[og::unit(rad)]
    pub dip: f32,
    /// The azimuth the bedding dips toward.
    #[og::unit(rad)]
    pub strike: f32,
    /// Stepped ledges notched out of its upper layers.
    #[og::default(2)]
    #[og::max(8)]
    pub ledges: u32,
    /// How far the deepest ledge cuts in, as a share of its width.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    pub ledgeDepth: f32,
    /// Chips taken off its edges and corners, their sizes over a power law.
    #[og::default(10)]
    #[og::max(64)]
    pub chips: u32,
    /// The largest chip, as a share of its least size.
    #[og::default(0.18)]
    #[og::min(0)]
    #[og::max(1)]
    pub chipSize: f32,
    /// The bedding noise's height, as a share of its least size.
    #[og::default(0.025)]
    #[og::min(0)]
    #[og::max(1)]
    pub relief: f32,
    /// Linear tessellation levels under the noise, four times the triangles each.
    #[og::default(3)]
    #[og::max(5)]
    pub detail: u32,
    /// Faces meeting at more than this shade apart.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(3.1416)]
    #[og::unit(rad)]
    pub crease: f32,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
    /// Register it as a physics mesh too.
    #[og::default(true)]
    pub physics: bool,
    /// Whether og.render.updateGeometry may rewrite it later.
    pub dynamic: bool,
}
```

<sub>Module `render` line 4203</sub>
