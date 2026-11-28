<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`path`](../path.md) · [index](../index.md)

<a id="type-CurveDesc"></a>

### `CurveDesc` (desc struct)

What makes a path (three.js's Curve; PathDesc is og.nav's path query).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `points` | `readonly Vector3[]` | `[]` | — | — | — | The points, in order: at least 2 (catmullRom, linear), 3n + 1 open or 3n closed (bezier). |
| `closed` | `boolean` | `false` | — | — | — | Join the last point to the first; t wraps. |
| `kind` | `PathKind` | `"catmullRom"` | — | — | — | How the points make the curve. |
| `tension` | `number` | `0.5` | 0 … 1 | — | — | catmullRom's tangent scale, as three.js's tension. |

```rust
/// What makes a path (three.js's Curve; PathDesc is og.nav's path query).
#[og::desc]
pub struct CurveDesc {
    /// The points, in order: at least 2 (catmullRom, linear), 3n + 1 open or 3n closed (bezier).
    pub points: List<Vector3>,
    /// Join the last point to the first; t wraps.
    pub closed: bool,
    /// How the points make the curve.
    pub kind: PathKind,
    /// catmullRom's tangent scale, as three.js's tension.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    pub tension: f32,
}
```

<sub>Module `path` line 27</sub>
