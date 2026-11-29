<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-PointsDesc"></a>

### `PointsDesc` (desc struct)

A point cloud drawn this frame only (immediate mode), as three.js Points with a PointsMaterial: a square per point facing the camera. Submit it every tick it should show (og.Points keeps a static set).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `points` | `readonly Vector3[]` | `[]` | — | `m` | — | The positions: world, or with screen CSS pixels from the top left, y down. |
| `colors` | `readonly Color[]` | `[]` | — | — | — | Per point linear colours; empty is `color` for all. |
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The linear colour. |
| `opacity` | `number` | `1` | 0 … 1 | — | — | The alpha. |
| `size` | `number` | `1` | ≥ 0 | — | — | The side of each square: world units with sizeAttenuation, else CSS pixels. |
| `sizeAttenuation` | `boolean` | `true` | — | — | — | Size in world units, smaller with distance, as three.js PointsMaterial.sizeAttenuation; false keeps every point `size` CSS pixels. |
| `depthTest` | `boolean` | `true` | — | — | — | Hidden behind nearer geometry; false draws them over the scene. |
| `screen` | `boolean` | `false` | — | — | — | Draw in screen space over the finished frame, positions and size in CSS pixels. |

```rust
/// A point cloud drawn this frame only (immediate mode), as three.js Points with a PointsMaterial: a square per point facing the camera. Submit it every tick it should show (og.Points keeps a static set).
#[og::desc]
pub struct PointsDesc {
    /// The positions: world, or with screen CSS pixels from the top left, y down.
    #[og::unit(m)]
    pub points: List<Vector3>,
    /// Per point linear colours; empty is `color` for all.
    pub colors: List<Color>,
    /// The linear colour.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// The side of each square: world units with sizeAttenuation, else CSS pixels.
    #[og::default(1)]
    #[og::min(0)]
    pub size: f32,
    /// Size in world units, smaller with distance, as three.js PointsMaterial.sizeAttenuation; false keeps every point `size` CSS pixels.
    #[og::default(true)]
    pub sizeAttenuation: bool,
    /// Hidden behind nearer geometry; false draws them over the scene.
    #[og::default(true)]
    pub depthTest: bool,
    /// Draw in screen space over the finished frame, positions and size in CSS pixels.
    pub screen: bool,
}
```

<sub>Module `render` line 4518</sub>
