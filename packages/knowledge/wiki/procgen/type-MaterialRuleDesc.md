<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-MaterialRuleDesc"></a>

### `MaterialRuleDesc` (desc struct)

One material rule: layer `layer` painted with `weight` times every band. A sample's layers take each rule's share of all the rules that reach it.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `layer` | `number` | `0` | ≤ 15 | — | — | The terrain layer it paints (0 to 15). |
| `weight` | `number` | `1` | 0 … 1000000 | — | — | Its weight against the other rules. |
| `bands` | `readonly MaterialBand[]` | `[]` | — | — | — | Its conditions; none paints everywhere. |

```rust
/// One material rule: layer `layer` painted with `weight` times every band. A sample's layers take each rule's share of all the rules that reach it.
#[og::desc]
pub struct MaterialRuleDesc {
    /// The terrain layer it paints (0 to 15).
    #[og::max(15)]
    pub layer: u32,
    /// Its weight against the other rules.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1000000)]
    pub weight: f32,
    /// Its conditions; none paints everywhere.
    pub bands: List<MaterialBand>,
}
```

<sub>Module `procgen` line 1157</sub>
