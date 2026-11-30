<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PreserveDesc"></a>

### `PreserveDesc` (desc struct)

Blends the heights back toward the source's: by the preserve weights given beside the desc (columns × rows in 0..1: 0 free, 1 the source's exact bits) and fully within `border` samples of the edge.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `border` | `number` | `0` | ≤ 4097 | — | — | Width in samples of the edge band pinned to the source; it overrides the weights. |

```rust
/// Blends the heights back toward the source's: by the preserve weights given beside the desc (columns × rows in 0..1: 0 free, 1 the source's exact bits) and fully within `border` samples of the edge.
#[og::desc]
pub struct PreserveDesc {
    /// Width in samples of the edge band pinned to the source; it overrides the weights.
    #[og::max(4097)]
    pub border: u32,
}
```

<sub>Module `procgen` line 1304</sub>
