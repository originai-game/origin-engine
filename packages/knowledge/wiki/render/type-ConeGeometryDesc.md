<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-ConeGeometryDesc"></a>

### `ConeGeometryDesc` (desc struct)

A cone along +Y centred at the origin, its tip up, as three.js ConeGeometry(radius, height, radialSegments, heightSegments, openEnded).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `radius` | `number` | `1` | ≥ 0 | `m` | — | The base's radius. |
| `height` | `number` | `1` | ≥ 0 | `m` | — | Its extent along y. |
| `radialSegments` | `number` | `32` | ≥ 3 | — | — | Segments around. |
| `heightSegments` | `number` | `1` | ≥ 1 | — | — | Rows along the height. |
| `openEnded` | `boolean` | `false` | — | — | — | Leave the base open. |
| `uvRepeat` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). |

```rust
/// A cone along +Y centred at the origin, its tip up, as three.js ConeGeometry(radius, height, radialSegments, heightSegments, openEnded).
#[og::desc]
pub struct ConeGeometryDesc {
    /// The base's radius.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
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
    /// Leave the base open.
    pub openEnded: bool,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
}
```

<sub>Module `render` line 3831</sub>
