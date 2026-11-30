<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-SiteBand"></a>

### `SiteBand` (struct)

A band of one terrain measure for site scoring: 1 from `min` to `max`, falling to 0 over `fade` past either end.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `min` | `number` | `0` | — | — | — | Where the band starts. |
| `max` | `number` | `0` | — | — | — | Where it ends. |
| `fade` | `number` | `0` | ≥ 0 | — | — | How far past either end it fades out; 0 is a hard edge. |

```rust
/// A band of one terrain measure for site scoring: 1 from `min` to `max`, falling to 0 over `fade` past either end.
pub struct SiteBand {
    /// Where the band starts.
    pub min: f32,
    /// Where it ends.
    pub max: f32,
    /// How far past either end it fades out; 0 is a hard edge.
    #[og::min(0)]
    pub fade: f32,
}
```

<sub>Module `procgen` line 1381</sub>
