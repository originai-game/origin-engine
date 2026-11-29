<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-CylinderGeometryDesc"></a>

### `CylinderGeometryDesc` (desc struct)

A cylinder (or a truncated cone) along +Y centred at the origin, as three.js CylinderGeometry(radiusTop, radiusBottom, height, radialSegments, heightSegments, openEnded, thetaStart, thetaLength).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `radiusTop` | `number` | `1` | ≥ 0 | `m` | — | The radius at the top. |
| `radiusBottom` | `number` | `1` | ≥ 0 | `m` | — | The radius at the bottom. |
| `height` | `number` | `1` | ≥ 0 | `m` | — | Its extent along y. |
| `radialSegments` | `number` | `32` | ≥ 3 | — | — | Segments around. |
| `heightSegments` | `number` | `1` | ≥ 1 | — | — | Rows along the height. |
| `openEnded` | `boolean` | `false` | — | — | — | Leave the ends open (no caps). |
| `thetaStart` | `number` | `0` | — | `rad` | — | Where the side starts around y, from +Z towards +X. |
| `thetaLength` | `number` | `6.283185307179586` | — | `rad` | — | How far around the side goes; 2 pi is whole. |
| `uvRepeat` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). |

```rust
/// A cylinder (or a truncated cone) along +Y centred at the origin, as three.js CylinderGeometry(radiusTop, radiusBottom, height, radialSegments, heightSegments, openEnded, thetaStart, thetaLength).
#[og::desc]
pub struct CylinderGeometryDesc {
    /// The radius at the top.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radiusTop: f32,
    /// The radius at the bottom.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radiusBottom: f32,
    /// Its extent along y.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// Segments around.
    #[og::default(32)]
    #[og::min(3)]
    pub radialSegments: u32,
    /// Rows along the height.
    #[og::default(1)]
    #[og::min(1)]
    pub heightSegments: u32,
    /// Leave the ends open (no caps).
    pub openEnded: bool,
    /// Where the side starts around y, from +Z towards +X.
    #[og::unit(rad)]
    pub thetaStart: f32,
    /// How far around the side goes; 2 pi is whole.
    #[og::default(6.283185307179586)]
    #[og::unit(rad)]
    pub thetaLength: f32,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
}
```

<sub>Module `render` line 3796</sub>
