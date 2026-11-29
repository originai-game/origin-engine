<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BiomesDesc"></a>

### `BiomesDesc` (desc struct)

The biome control map: moisture, then each rule's weight on its layer's channel (the most any rule gives). Its pages cover the highest layer a rule names.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `moisture` | `MoistureDesc` | `{}` | — | — | — | How moisture is made. |
| `rules` | `readonly BiomeRuleDesc[]` | `[]` | — | — | — | The rules. |

```rust
/// The biome control map: moisture, then each rule's weight on its layer's channel (the most any rule gives). Its pages cover the highest layer a rule names.
#[og::desc]
pub struct BiomesDesc {
    /// How moisture is made.
    pub moisture: MoistureDesc,
    /// The rules.
    pub rules: List<BiomeRuleDesc>,
}
```

<sub>Module `procgen` line 1145</sub>
