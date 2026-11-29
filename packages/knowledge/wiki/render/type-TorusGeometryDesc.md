<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-TorusGeometryDesc"></a>

### `TorusGeometryDesc` (desc struct)

A torus in the xy plane around +Z, as three.js TorusGeometry(radius, tube, radialSegments, tubularSegments, arc).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `radius` | `number` | `1` | ≥ 0 | `m` | — | From the centre to the tube's centre. |
| `tube` | `number` | `0.4` | ≥ 0 | `m` | — | The tube's radius. |
| `radialSegments` | `number` | `12` | ≥ 2 | — | — | Segments around the tube. |
| `tubularSegments` | `number` | `48` | ≥ 3 | — | — | Segments around the ring. |
| `arc` | `number` | `6.283185307179586` | — | `rad` | — | How far around the ring goes. |
| `uvRepeat` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). |

```rust
/// A torus in the xy plane around +Z, as three.js TorusGeometry(radius, tube, radialSegments, tubularSegments, arc).
#[og::desc]
pub struct TorusGeometryDesc {
    /// From the centre to the tube's centre.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// The tube's radius.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::unit(m)]
    pub tube: f32,
    /// Segments around the tube.
    #[og::default(12)]
    #[og::min(2)]
    pub radialSegments: u32,
    /// Segments around the ring.
    #[og::default(48)]
    #[og::min(3)]
    pub tubularSegments: u32,
    /// How far around the ring goes.
    #[og::default(6.283185307179586)]
    #[og::unit(rad)]
    pub arc: f32,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
}
```

<sub>Module `render` line 3891</sub>
