<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="type-PathDesc"></a>

### `PathDesc` (desc struct)

A path query.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `nav` | `Navigation` | `0` | — | — | — | The grid or navmesh. |
| `from` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The start. |
| `to` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The end. |
| `algorithm` | `NavAlgorithm` | `"jps"` | — | — | — | The grid search. |
| `smooth` | `boolean` | `true` | — | — | — | Pull a grid path straight where nothing is in the way. |
| `radius` | `number` | `0` | 0 … 10 | `m` | — | Keep this clear of grid walls when smoothing. |
| `areaCosts` | `readonly number[]` | `[]` | — | — | — | On a navmesh: per area id, the cost of a metre in it, as og.NavFilter's. |
| `excluded` | `readonly number[]` | `[]` | — | — | — | On a navmesh: area ids the path never enters. |

```rust
/// A path query.
#[og::desc]
pub struct PathDesc {
    /// The grid or navmesh.
    pub nav: Navigation,
    /// The start.
    #[og::unit(m)]
    pub from: Vector3,
    /// The end.
    #[og::unit(m)]
    pub to: Vector3,
    /// The grid search.
    pub algorithm: NavAlgorithm,
    /// Pull a grid path straight where nothing is in the way.
    #[og::default(true)]
    pub smooth: bool,
    /// Keep this clear of grid walls when smoothing.
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(m)]
    pub radius: f32,
    /// On a navmesh: per area id, the cost of a metre in it, as og.NavFilter's.
    pub areaCosts: List<f32>,
    /// On a navmesh: area ids the path never enters.
    pub excluded: List<u32>,
}
```

<sub>Module `nav` line 442</sub>
