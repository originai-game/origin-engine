<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-EditShape"></a>

### `EditShape` (desc struct)

An outline in metres along x and z (a Vector2's y is z): about a terrain's centre in a terrain edit, in the world frame in a placement edit.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `EditShapeKind` | `"circle"` | — | — | — | What it outlines. |
| `centre` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | — | circle: its centre. |
| `radius` | `number` | `10` | ≥ 0 | `m` | — | circle: its radius. |
| `points` | `readonly Vector2[]` | `[]` | — | `m` | — | polygon: its corners; path: its points. |
| `width` | `number` | `4` | ≥ 0 | `m` | — | path: its full width. |

```rust
/// An outline in metres along x and z (a Vector2's y is z): about a terrain's centre in a terrain edit, in the world frame in a placement edit.
#[og::desc]
pub struct EditShape {
    /// What it outlines.
    pub kind: EditShapeKind,
    /// circle: its centre.
    #[og::unit(m)]
    pub centre: Vector2,
    /// circle: its radius.
    #[og::default(10)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// polygon: its corners; path: its points.
    #[og::unit(m)]
    pub points: List<Vector2>,
    /// path: its full width.
    #[og::default(4)]
    #[og::min(0)]
    #[og::unit(m)]
    pub width: f32,
}
```

<sub>Module `procgen` line 1516</sub>
