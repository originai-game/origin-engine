<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="type-NavPath"></a>

### `NavPath` (struct)

A path.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `points` | `readonly Vector3[]` | `[]` | — | — | — | Its corners, start and end included. |
| `length` | `number` | `0` | — | `m` | — | Its length. |
| `complete` | `boolean` | `false` | — | — | — | Whether it reaches the end (false: it stops at the reachable point nearest it). |
| `expanded` | `number` | `0` | — | — | — | Cells or polygons the search took off its open list. |
| `algorithm` | `string` | `""` | — | — | — | What ran: jps, astar or navmesh. |
| `links` | `readonly number[]` | `[]` | — | — | — | Where it crosses off-mesh links: each an index into points, the link's start (the next point is where it lands). |

```rust
/// A path.
pub struct NavPath {
    /// Its corners, start and end included.
    pub points: List<Vector3>,
    /// Its length.
    #[og::unit(m)]
    pub length: f32,
    /// Whether it reaches the end (false: it stops at the reachable point nearest it).
    pub complete: bool,
    /// Cells or polygons the search took off its open list.
    pub expanded: u32,
    /// What ran: jps, astar or navmesh.
    pub algorithm: String,
    /// Where it crosses off-mesh links: each an index into points, the link's start (the next point is where it lands).
    pub links: List<u32>,
}
```

<sub>Module `nav` line 469</sub>
