<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-SphereGeometryDesc"></a>

### `SphereGeometryDesc` (desc struct)

A UV sphere centred at the origin, as three.js SphereGeometry(radius, widthSegments, heightSegments).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `radius` | `number` | `1` | ≥ 0 | `m` | — | Its radius. |
| `widthSegments` | `number` | `32` | ≥ 3 | — | — | Segments around the equator. |
| `heightSegments` | `number` | `16` | ≥ 2 | — | — | Rings from pole to pole. |
| `uvRepeat` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How many times a texture repeats across it, along u and v: its UVs run 0 to uvRepeat instead of 0 to 1 (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). A ground grid every 10 m on a 1,600 m plane is uvRepeat 160 160. |

```rust
/// A UV sphere centred at the origin, as three.js SphereGeometry(radius, widthSegments, heightSegments).
#[og::desc]
pub struct SphereGeometryDesc {
    /// Its radius.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Segments around the equator.
    #[og::default(32)]
    #[og::min(3)]
    pub widthSegments: u32,
    /// Rings from pole to pole.
    #[og::default(16)]
    #[og::min(2)]
    pub heightSegments: u32,
    /// How many times a texture repeats across it, along u and v: its UVs run 0 to uvRepeat instead of 0 to 1 (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). A ground grid every 10 m on a 1,600 m plane is uvRepeat 160 160.
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
}
```

<sub>Module `render` line 3256</sub>
