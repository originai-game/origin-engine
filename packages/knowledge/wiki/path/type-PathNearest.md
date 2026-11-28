<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`path`](../path.md) · [index](../index.md)

<a id="type-PathNearest"></a>

### `PathNearest` (struct)

The point of a path nearest another point.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `t` | `number` | `0` | — | `ratio` | — | Its arc-length parameter, 0 to 1. |
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where it is. |
| `distance` | `number` | `0` | — | `m` | — | How far it is from the point asked about. |

```rust
/// The point of a path nearest another point.
pub struct PathNearest {
    /// Its arc-length parameter, 0 to 1.
    #[og::unit(ratio)]
    pub t: f32,
    /// Where it is.
    #[og::unit(m)]
    pub position: Vector3,
    /// How far it is from the point asked about.
    #[og::unit(m)]
    pub distance: f32,
}
```

<sub>Module `path` line 54</sub>
