<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-MaterialBreakupDesc"></a>

### `MaterialBreakupDesc` (desc struct)

The breakup noise the bands add to their inputs: world-space fbm.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `wavelength` | `number` | `48` | ≥ 0.001 | `m` | — | Metres across its largest features. |
| `octaves` | `number` | `4` | 1 … 12 | — | — | Its octaves. |

```rust
/// The breakup noise the bands add to their inputs: world-space fbm.
#[og::desc]
pub struct MaterialBreakupDesc {
    /// Metres across its largest features.
    #[og::default(48)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub wavelength: f32,
    /// Its octaves.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(12)]
    pub octaves: u32,
}
```

<sub>Module `procgen` line 1177</sub>
