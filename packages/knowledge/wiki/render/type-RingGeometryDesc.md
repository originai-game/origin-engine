<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-RingGeometryDesc"></a>

### `RingGeometryDesc` (desc struct)

A flat ring in the xy plane facing +Z, as three.js RingGeometry(innerRadius, outerRadius, thetaSegments, phiSegments, thetaStart, thetaLength).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `innerRadius` | `number` | `0.5` | ≥ 0 | `m` | — | The hole's radius. |
| `outerRadius` | `number` | `1` | ≥ 0 | `m` | — | The ring's radius. |
| `thetaSegments` | `number` | `32` | ≥ 3 | — | — | Segments around. |
| `phiSegments` | `number` | `1` | ≥ 1 | — | — | Rings from the inside out. |
| `thetaStart` | `number` | `0` | — | `rad` | — | Where it starts, from +X towards +Y. |
| `thetaLength` | `number` | `6.283185307179586` | — | `rad` | — | How far around it goes. |
| `uvRepeat` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). |

```rust
/// A flat ring in the xy plane facing +Z, as three.js RingGeometry(innerRadius, outerRadius, thetaSegments, phiSegments, thetaStart, thetaLength).
#[og::desc]
pub struct RingGeometryDesc {
    /// The hole's radius.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::unit(m)]
    pub innerRadius: f32,
    /// The ring's radius.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub outerRadius: f32,
    /// Segments around.
    #[og::default(32)]
    #[og::min(3)]
    pub thetaSegments: u32,
    /// Rings from the inside out.
    #[og::default(1)]
    #[og::min(1)]
    pub phiSegments: u32,
    /// Where it starts, from +X towards +Y.
    #[og::unit(rad)]
    pub thetaStart: f32,
    /// How far around it goes.
    #[og::default(6.283185307179586)]
    #[og::unit(rad)]
    pub thetaLength: f32,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
}
```

<sub>Module `render` line 3910</sub>
