<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-ShoreDesc"></a>

### `ShoreDesc` (desc struct)

Flattens the band either side of the terrain's sea level (which it needs): flat at the level, the land's own slope again at the band's edge.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `2` | 0 … 1000000 | `m` | — | The band's half width in height. |

```rust
/// Flattens the band either side of the terrain's sea level (which it needs): flat at the level, the land's own slope again at the band's edge.
#[og::desc]
pub struct ShoreDesc {
    /// The band's half width in height.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub width: f32,
}
```

<sub>Module `procgen` line 1271</sub>
