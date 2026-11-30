<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-RoadPart"></a>

### `RoadPart` (desc struct)

A band of a road a roads stage paints: from the previous part's `to` (the road's line, for the first) out to its own, either side.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `to` | `number` | `1` | ≥ 0.001 | `m` | — | Metres from the road's line the band reaches. |
| `layer` | `number` | `0` | ≤ 15 | — | — | The terrain layer it paints, 0 to 15. |

```rust
/// A band of a road a roads stage paints: from the previous part's `to` (the road's line, for the first) out to its own, either side.
#[og::desc]
pub struct RoadPart {
    /// Metres from the road's line the band reaches.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub to: f32,
    /// The terrain layer it paints, 0 to 15.
    #[og::max(15)]
    pub layer: u32,
}
```

<sub>Module `procgen` line 1521</sub>
