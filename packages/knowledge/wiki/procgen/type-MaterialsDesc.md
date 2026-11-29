<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-MaterialsDesc"></a>

### `MaterialsDesc` (desc struct)

The material control map: each rule's weight over the fields its bands read, normalised over the rules, written on its layer's channel. Its pages cover the highest layer a rule names.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `moisture` | `MoistureDesc` | `{}` | — | — | — | How the moisture input is made. |
| `convexity` | `number` | `24` | ≥ 0 | `m` | — | Metres across the square the convexity input compares the ground with. |
| `exposure` | `Vector3` | `{ x: 0, y: 1, z: 0 }` | — | — | — | The direction the exposure input measures against (y up), such as the sun's or the prevailing wind's. |
| `breakup` | `MaterialBreakupDesc` | `{}` | — | — | — | The breakup noise. |
| `rules` | `readonly MaterialRuleDesc[]` | `[]` | — | — | — | The rules. |

```rust
/// The material control map: each rule's weight over the fields its bands read, normalised over the rules, written on its layer's channel. Its pages cover the highest layer a rule names.
#[og::desc]
pub struct MaterialsDesc {
    /// How the moisture input is made.
    pub moisture: MoistureDesc,
    /// Metres across the square the convexity input compares the ground with.
    #[og::default(24)]
    #[og::min(0)]
    #[og::unit(m)]
    pub convexity: f32,
    /// The direction the exposure input measures against (y up), such as the sun's or the prevailing wind's.
    #[og::default(0, 1, 0)]
    pub exposure: Vector3,
    /// The breakup noise.
    pub breakup: MaterialBreakupDesc,
    /// The rules.
    pub rules: List<MaterialRuleDesc>,
}
```

<sub>Module `procgen` line 1293</sub>
