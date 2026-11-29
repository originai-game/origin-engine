<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainChannelDesc"></a>

### `TerrainChannelDesc` (desc struct)

An authored valley or river centre line in terrain-local xyz metres. The existing river carver's parabolic section lowers toward the line's y minus depth, never raises ground. Repeated river lines form a network by sharing endpoints; the game specifies every branch. Applied after automatic processing, before preservation and biome painting.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `points` | `readonly Vector3[]` | `[]` | — | — | — | At least two finite xyz points with distinct consecutive xz positions. |
| `width` | `number` | `0` | 0 … 1000000 | — | — | Required full width in metres, 0.001..1000000; zero is refused. |
| `depth` | `number` | `0` | 0 … 1000000 | — | — | Distance below the line's y to carve the bed; zero places a valley floor at the line. |
| `river` | `boolean` | `false` | — | — | — | Mark as a river: y must not rise downstream; its declared segment lengths contribute to riverLength. |

```rust
/// An authored valley or river centre line in terrain-local xyz metres. The existing river carver's parabolic section lowers toward the line's y minus depth, never raises ground. Repeated river lines form a network by sharing endpoints; the game specifies every branch. Applied after automatic processing, before preservation and biome painting.
#[og::desc]
pub struct TerrainChannelDesc {
    /// At least two finite xyz points with distinct consecutive xz positions.
    pub points: List<Vector3>,
    /// Required full width in metres, 0.001..1000000; zero is refused.
    #[og::min(0)]
    #[og::max(1000000)]
    pub width: f32,
    /// Distance below the line's y to carve the bed; zero places a valley floor at the line.
    #[og::min(0)]
    #[og::max(1000000)]
    pub depth: f32,
    /// Mark as a river: y must not rise downstream; its declared segment lengths contribute to riverLength.
    pub river: bool,
}
```

<sub>Module `procgen` line 1001</sub>
