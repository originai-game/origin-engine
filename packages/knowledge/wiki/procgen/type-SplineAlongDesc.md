<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-SplineAlongDesc"></a>

### `SplineAlongDesc` (desc struct)

Instances laid along a spline: posts, lamps, rocks, kerb stones; with `stretch`, a panel between each two stations (a fence's rails, a wall's run).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `number` | `0` | ≤ 65535 | — | — | Their kind, 0 to 65535. |
| `tags` | `number` | `0` | — | — | — | Bits every one carries. |
| `seed` | `number` | `0` | — | — | — | The stream's seed: `world.resource(og.Rng)`'s value `.fork("lamps").seed`. |
| `spacing` | `number` | `10` | ≥ 0.001 | `m` | — | Metres between two along the line. |
| `from` | `number` | `0` | ≥ 0 | `m` | — | Distance along the line the first stands at. |
| `to` | `number` | `0` | ≥ 0 | `m` | — | Distance along the line they stop at; 0 its end. |
| `offsets` | `readonly number[]` | `[]` | — | `m` | — | Lateral offsets, right positive: each station lays one at each (none: one on the line). |
| `jitter` | `number` | `0` | ≥ 0 | `m` | — | How far each moves along the line at random (half of it either way). |
| `lateralJitter` | `number` | `0` | ≥ 0 | `m` | — | How far each moves across the line at random (half of it either way). |
| `chance` | `number` | `1` | 0 … 1 | `ratio` | — | The chance each is kept. |
| `facing` | `SplineFacing` | `"along"` | — | — | — | Which way they face. |
| `lean` | `number` | `0` | 0 … 1 | `ratio` | — | How far they lean with the ground: 0 upright, 1 along its normal. |
| `minScale` | `number` | `1` | ≥ 0 | — | — | The smallest uniform scale. |
| `maxScale` | `number` | `1` | ≥ 0 | — | — | The largest uniform scale. |
| `stretch` | `number` | `0` | ≥ 0 | `m` | — | A panel's length along its own +Z: each is laid at the middle of two stations, stretched and pitched along their chord. 0: posts. |
| `onGround` | `boolean` | `true` | — | — | — | Stand on the ground; otherwise at the line's heights (a bridge's railing). |
| `skip` | `readonly Vector2[]` | `[]` | — | `m` | — | Distance ranges along the line [from, to] laid nothing in. |

```rust
/// Instances laid along a spline: posts, lamps, rocks, kerb stones; with `stretch`, a panel between each two stations (a fence's rails, a wall's run).
#[og::desc]
pub struct SplineAlongDesc {
    /// Their kind, 0 to 65535.
    #[og::max(65535)]
    pub kind: u32,
    /// Bits every one carries.
    pub tags: u32,
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("lamps").seed`.
    pub seed: u32,
    /// Metres between two along the line.
    #[og::default(10)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub spacing: f32,
    /// Distance along the line the first stands at.
    #[og::min(0)]
    #[og::unit(m)]
    pub from: f32,
    /// Distance along the line they stop at; 0 its end.
    #[og::min(0)]
    #[og::unit(m)]
    pub to: f32,
    /// Lateral offsets, right positive: each station lays one at each (none: one on the line).
    #[og::unit(m)]
    pub offsets: List<f32>,
    /// How far each moves along the line at random (half of it either way).
    #[og::min(0)]
    #[og::unit(m)]
    pub jitter: f32,
    /// How far each moves across the line at random (half of it either way).
    #[og::min(0)]
    #[og::unit(m)]
    pub lateralJitter: f32,
    /// The chance each is kept.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub chance: f32,
    /// Which way they face.
    pub facing: SplineFacing,
    /// How far they lean with the ground: 0 upright, 1 along its normal.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub lean: f32,
    /// The smallest uniform scale.
    #[og::default(1)]
    #[og::min(0)]
    pub minScale: f32,
    /// The largest uniform scale.
    #[og::default(1)]
    #[og::min(0)]
    pub maxScale: f32,
    /// A panel's length along its own +Z: each is laid at the middle of two stations, stretched and pitched along their chord. 0: posts.
    #[og::min(0)]
    #[og::unit(m)]
    pub stretch: f32,
    /// Stand on the ground; otherwise at the line's heights (a bridge's railing).
    #[og::default(true)]
    pub onGround: bool,
    /// Distance ranges along the line [from, to] laid nothing in.
    #[og::unit(m)]
    pub skip: List<Vector2>,
}
```

<sub>Module `procgen` line 1846</sub>
