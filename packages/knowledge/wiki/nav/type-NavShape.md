<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="type-NavShape"></a>

### `NavShape` (desc struct)

A volume over a navmesh's floor: an obstacle (og.nav.carve) or an area (og.nav.setArea).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `NavShapeKind` | `"box"` | — | — | — | Which shape. |
| `min` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | box: its lowest corner; convex: its bottom (min.y). |
| `max` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | box: its highest corner; convex: its top (max.y). |
| `center` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | orientedBox: its centre; cylinder: the middle of its base. |
| `size` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | orientedBox: its full size before the turn. |
| `yaw` | `number` | `0` | — | `rad` | — | orientedBox: its turn about +y. |
| `radius` | `number` | `0` | ≥ 0 | `m` | — | cylinder: its radius. |
| `height` | `number` | `0` | ≥ 0 | `m` | — | cylinder: its height. |
| `points` | `readonly Vector3[]` | `[]` | — | — | — | convex: its outline's corners (their y is ignored). |

```rust
/// A volume over a navmesh's floor: an obstacle (og.nav.carve) or an area (og.nav.setArea).
#[og::desc]
pub struct NavShape {
    /// Which shape.
    pub kind: NavShapeKind,
    /// box: its lowest corner; convex: its bottom (min.y).
    #[og::unit(m)]
    pub min: Vector3,
    /// box: its highest corner; convex: its top (max.y).
    #[og::unit(m)]
    pub max: Vector3,
    /// orientedBox: its centre; cylinder: the middle of its base.
    #[og::unit(m)]
    pub center: Vector3,
    /// orientedBox: its full size before the turn.
    #[og::unit(m)]
    pub size: Vector3,
    /// orientedBox: its turn about +y.
    #[og::unit(rad)]
    pub yaw: f32,
    /// cylinder: its radius.
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// cylinder: its height.
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// convex: its outline's corners (their y is ignored).
    pub points: List<Vector3>,
}
```

<sub>Module `nav` line 352</sub>
