<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-Lines"></a>

### `og.Lines` (component)

Draws a geometry's vertices as lines at the entity's MatrixWorld, every frame (three.js Line, LineSegments or LineLoop over a BufferGeometry): a static set of lines kept as data, a level's outline, a track, a constellation. The vertices are taken in order (the geometry's indices are not read), with its vertex colours times color.

Token `og.Lines`, registered under the schema name `og.Lines`; its value type is `Lines`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `geometry` | `Geometry` | `0` | — | — | — | The vertices (og.render.bufferGeometry: an unindexed one of any count). |
| `mode` | `LineMode` | `"strip"` | — | — | — | How the vertices join. |
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The linear colour, times the vertex colours. |
| `opacity` | `number` | `1` | 0 … 1 | — | tunable | The alpha. |
| `width` | `number` | `1` | ≥ 0 | — | tunable | CSS pixels, or world units with worldUnits. |
| `worldUnits` | `boolean` | `false` | — | — | — | Width in world units. |
| `depthTest` | `boolean` | `true` | — | — | — | Hidden behind nearer geometry. |
| `dashSize` | `number` | `0` | ≥ 0 | — | — | Dashes' length in world units along the line; 0 is solid (three.js LineDashedMaterial.dashSize). |
| `gapSize` | `number` | `1` | ≥ 0 | — | — | Gaps' length between dashes. |
| `visible` | `boolean` | `true` | — | — | — | Whether it is drawn. |
| `layers` | `number` | `1` | — | — | — | Three.js layers, as Mesh.layers: drawn by every camera whose mask shares a bit with it (og.Camera, og.CameraView, og.Mirror). |

```rust
/// Draws a geometry's vertices as lines at the entity's MatrixWorld, every frame (three.js Line, LineSegments or LineLoop over a BufferGeometry): a static set of lines kept as data, a level's outline, a track, a constellation. The vertices are taken in order (the geometry's indices are not read), with its vertex colours times color.
#[og::component]
pub struct Lines {
    /// The vertices (og.render.bufferGeometry: an unindexed one of any count).
    pub geometry: Geometry,
    /// How the vertices join.
    pub mode: LineMode,
    /// The linear colour, times the vertex colours.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub opacity: f32,
    /// CSS pixels, or world units with worldUnits.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub width: f32,
    /// Width in world units.
    pub worldUnits: bool,
    /// Hidden behind nearer geometry.
    #[og::default(true)]
    pub depthTest: bool,
    /// Dashes' length in world units along the line; 0 is solid (three.js LineDashedMaterial.dashSize).
    #[og::min(0)]
    pub dashSize: f32,
    /// Gaps' length between dashes.
    #[og::default(1)]
    #[og::min(0)]
    pub gapSize: f32,
    /// Whether it is drawn.
    #[og::default(true)]
    pub visible: bool,
    /// Three.js layers, as Mesh.layers: drawn by every camera whose mask shares a bit with it (og.Camera, og.CameraView, og.Mirror).
    #[og::default(1)]
    pub layers: u32,
}
```

<sub>Module `render` line 4643</sub>
