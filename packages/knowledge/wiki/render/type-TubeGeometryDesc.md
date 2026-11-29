<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-TubeGeometryDesc"></a>

### `TubeGeometryDesc` (desc struct)

A tube along a curve, as three.js TubeGeometry(curve, tubularSegments, radius, radialSegments, closed): its rings are evenly spaced along the curve's length (three.js getPointAt), u runs along it, v around. The curve is `path` when set (an og.path, whatever its kind, followed exactly: a scene's or a timeline's path becomes a tube), otherwise new CatmullRomCurve3(points, closed, 'centripetal') through `points`, which may come from anywhere: a rope's points, a spline a tool made.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `points` | `readonly Vector3[]` | `[]` | — | `m` | — | The points the curve passes through, in order (at least two), when `path` is 0. |
| `path` | `Path` | `0` | — | — | — | A path (og.path.create, or a scene's `path` by og.path.find) the tube follows instead of the points: its own curve, kind and closed flag (`closed` is the path's then). 0 uses the points. |
| `tubularSegments` | `number` | `64` | ≥ 1 | — | — | Segments along the tube. |
| `radius` | `number` | `1` | ≥ 0 | `m` | — | The tube's radius. |
| `radialSegments` | `number` | `8` | ≥ 3 | — | — | Segments around it. |
| `closed` | `boolean` | `false` | — | — | — | Join the last point back to the first. |
| `uvRepeat` | `Vector2` | `{ x: 1, y: 1 }` | — | — | — | How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). |

```rust
/// A tube along a curve, as three.js TubeGeometry(curve, tubularSegments, radius, radialSegments, closed): its rings are evenly spaced along the curve's length (three.js getPointAt), u runs along it, v around. The curve is `path` when set (an og.path, whatever its kind, followed exactly: a scene's or a timeline's path becomes a tube), otherwise new CatmullRomCurve3(points, closed, 'centripetal') through `points`, which may come from anywhere: a rope's points, a spline a tool made.
#[og::desc]
pub struct TubeGeometryDesc {
    /// The points the curve passes through, in order (at least two), when `path` is 0.
    #[og::unit(m)]
    pub points: List<Vector3>,
    /// A path (og.path.create, or a scene's `path` by og.path.find) the tube follows instead of the points: its own curve, kind and closed flag (`closed` is the path's then). 0 uses the points.
    pub path: Path,
    /// Segments along the tube.
    #[og::default(64)]
    #[og::min(1)]
    pub tubularSegments: u32,
    /// The tube's radius.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Segments around it.
    #[og::default(8)]
    #[og::min(3)]
    pub radialSegments: u32,
    /// Join the last point back to the first.
    pub closed: bool,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
}
```

<sub>Module `render` line 3978</sub>
