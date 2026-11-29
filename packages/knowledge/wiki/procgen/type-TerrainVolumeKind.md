<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainVolumeKind"></a>

### `TerrainVolumeKind` (enum)

What a terrain volume does to the ground.

A string: one of the variants below. The zero value is `"tunnel"`.

| Variant | Doc |
|---|---|
| `"tunnel"` | Carve a tunnel: a tube along `points`, `radius` metres at each point (the last radius repeats), on a Catmull-Rom spline through them when `spline`. |
| `"cave"` | Carve caves where 3D world-space `noise` exceeds `threshold`, inside the box `min` to `max`. |
| `"arch"` | Add an arch of rock: a tube `radius[0]` metres thick along a half ellipse from `points[0]` to `points[1]`, its top `height` metres above their line and its feet sunk into the ground. |

```rust
/// What a terrain volume does to the ground.
pub enum TerrainVolumeKind {
    /// Carve a tunnel: a tube along `points`, `radius` metres at each point (the last radius repeats), on a Catmull-Rom spline through them when `spline`.
    tunnel,
    /// Carve caves where 3D world-space `noise` exceeds `threshold`, inside the box `min` to `max`.
    cave,
    /// Add an arch of rock: a tube `radius[0]` metres thick along a half ellipse from `points[0]` to `points[1]`, its top `height` metres above their line and its feet sunk into the ground.
    arch,
}
```

<sub>Module `procgen` line 2109</sub>
