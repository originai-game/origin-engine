<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-RiverCarveDesc"></a>

### `RiverCarveDesc` (desc struct)

Drainage-accumulation river carving pass.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `threshold` | `number` | `400` | ≥ 1 | — | — | Upstream sample count required before carving a channel. |
| `depth` | `number` | `2` | 0 … 1000000 | `m` | — | Maximum carved channel depth. |
| `width` | `number` | `6` | 0 … 1000000 | `m` | — | Half-width of carved river channels. |

```rust
/// Drainage-accumulation river carving pass.
#[og::desc]
pub struct RiverCarveDesc {
    /// Upstream sample count required before carving a channel.
    #[og::default(400)]
    #[og::min(1)]
    pub threshold: u32,
    /// Maximum carved channel depth.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub depth: f32,
    /// Half-width of carved river channels.
    #[og::default(6)]
    #[og::min(0)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub width: f32,
}
```

<sub>Module `procgen` line 455</sub>
