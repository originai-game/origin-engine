<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-LatheGeometryDesc"></a>

### `LatheGeometryDesc` (desc struct)

A profile turned round +Y, as three.js LatheGeometry(points, segments, phiStart, phiLength): vases, bottles, columns, wheels. three.js's vertices, indices and smooth normals; u round the axis, v along the profile (flipped to run down the image). A whole turn's seam meets exactly.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `points` | `readonly Vector2[]` | `[]` | — | `m` | — | The profile, x the distance from the axis and y the height, in order (at least two). Without it, three.js's default (0, -0.5), (0.5, 0), (0, 0.5). |
| `segments` | `number` | `12` | ≥ 1 | — | — | Segments round the axis. |
| `phiStart` | `number` | `0` | — | `rad` | — | Where the turn starts, from +Z towards +X. |
| `phiLength` | `number` | `6.283185307179586` | — | `rad` | — | How far it turns; 2 pi is whole (clamped to it). |
| `uvRepeat` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). |
| `physics` | `boolean` | `true` | — | — | — | Register it as a physics mesh too. |
| `dynamic` | `boolean` | `false` | — | — | — | Whether og.render.updateGeometry may rewrite it later. |

```rust
/// A profile turned round +Y, as three.js LatheGeometry(points, segments, phiStart, phiLength): vases, bottles, columns, wheels. three.js's vertices, indices and smooth normals; u round the axis, v along the profile (flipped to run down the image). A whole turn's seam meets exactly.
#[og::desc]
pub struct LatheGeometryDesc {
    /// The profile, x the distance from the axis and y the height, in order (at least two). Without it, three.js's default (0, -0.5), (0.5, 0), (0, 0.5).
    #[og::unit(m)]
    pub points: List<Vector2>,
    /// Segments round the axis.
    #[og::default(12)]
    #[og::min(1)]
    pub segments: u32,
    /// Where the turn starts, from +Z towards +X.
    #[og::unit(rad)]
    pub phiStart: f32,
    /// How far it turns; 2 pi is whole (clamped to it).
    #[og::default(6.283185307179586)]
    #[og::unit(rad)]
    pub phiLength: f32,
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

<sub>Module `render` line 4146</sub>
