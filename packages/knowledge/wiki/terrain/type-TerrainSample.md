<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="type-TerrainSample"></a>

### `TerrainSample` (struct)

The terrain under a point.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `height` | `number` | `0` | — | `m` | — | The world y of the surface (the triangles drawn at the finest level and collided with) on the terrain's up axis through (x, z): straight down for a terrain turned only about y. |
| `normal` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | The surface normal, smoothed between samples as the renderer shades it. |
| `slope` | `number` | `0` | — | `deg` | — | The normal's angle from straight up. |
| `inside` | `boolean` | `false` | — | — | — | Whether the point is over the terrain (outside, the nearest edge answers). |
| `hole` | `boolean` | `false` | — | — | — | Whether the point is over one of its holes: nothing collides there, and `height` is the surface the hole was cut from. |
| `layer` | `number` | `0` | — | — | — | The dominant material layer index at this point from the control map (0 when the terrain has no control map). |

```rust
/// The terrain under a point.
pub struct TerrainSample {
    /// The world y of the surface (the triangles drawn at the finest level and collided with) on the terrain's up axis through (x, z): straight down for a terrain turned only about y.
    #[og::unit(m)]
    pub height: f32,
    /// The surface normal, smoothed between samples as the renderer shades it.
    pub normal: Vector3,
    /// The normal's angle from straight up.
    #[og::unit(deg)]
    pub slope: f32,
    /// Whether the point is over the terrain (outside, the nearest edge answers).
    pub inside: bool,
    /// Whether the point is over one of its holes: nothing collides there, and `height` is the surface the hole was cut from.
    pub hole: bool,
    /// The dominant material layer index at this point from the control map (0 when the terrain has no control map).
    pub layer: u32,
}
```

<sub>Module `terrain` line 526</sub>
