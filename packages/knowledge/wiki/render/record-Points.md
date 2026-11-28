<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-Points"></a>

### `og.Points` (component)

Draws a geometry's vertices as a point cloud at the entity's MatrixWorld, every frame (three.js Points over a BufferGeometry): star fields, scanned surfaces, sparse markers kept as data. Vertex colours times color.

Token `og.Points`, registered under the schema name `og.Points`; its value type is `Points`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `geometry` | `Geometry` | `0` | — | — | — | The vertices. |
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The linear colour, times the vertex colours. |
| `opacity` | `number` | `1` | 0 … 1 | — | tunable | The alpha. |
| `size` | `number` | `1` | ≥ 0 | — | tunable | World units with sizeAttenuation, else CSS pixels. |
| `sizeAttenuation` | `boolean` | `true` | — | — | — | Size in world units, smaller with distance. |
| `depthTest` | `boolean` | `true` | — | — | — | Hidden behind nearer geometry. |
| `visible` | `boolean` | `true` | — | — | — | Whether it is drawn. |
| `layers` | `number` | `1` | — | — | — | Three.js layers, as Mesh.layers: drawn by every camera whose mask shares a bit with it (og.Camera, og.CameraView, og.Mirror). |

```rust
/// Draws a geometry's vertices as a point cloud at the entity's MatrixWorld, every frame (three.js Points over a BufferGeometry): star fields, scanned surfaces, sparse markers kept as data. Vertex colours times color.
#[og::component]
pub struct Points {
    /// The vertices.
    pub geometry: Geometry,
    /// The linear colour, times the vertex colours.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub opacity: f32,
    /// World units with sizeAttenuation, else CSS pixels.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub size: f32,
    /// Size in world units, smaller with distance.
    #[og::default(true)]
    pub sizeAttenuation: bool,
    /// Hidden behind nearer geometry.
    #[og::default(true)]
    pub depthTest: bool,
    /// Whether it is drawn.
    #[og::default(true)]
    pub visible: bool,
    /// Three.js layers, as Mesh.layers: drawn by every camera whose mask shares a bit with it (og.Camera, og.CameraView, og.Mirror).
    #[og::default(1)]
    pub layers: u32,
}
```

<sub>Module `render` line 4590</sub>
