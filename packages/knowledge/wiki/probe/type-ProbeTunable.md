<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ProbeTunable"></a>

### `ProbeTunable` (struct)

One published tunable parameter and the range it means something over.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `path` | `string` | `""` | — | — | — | Where the value lives, as `Health.hp`. |
| `authoredTarget` | `AuthoredTarget` | `{ scene: "", entity: "", component: "", field: "" }` | — | — | optional | Source-edit target; absent for runtime-only or unauthored fields. Discovery does not guarantee the expression is a writable literal. |
| `label` | `string` | `""` | — | — | optional | The person-facing name. |
| `min` | `number` | `0` | — | — | optional | The smallest meaningful value. |
| `max` | `number` | `0` | — | — | optional | The largest meaningful value. |
| `step` | `number` | `0` | — | — | optional | Tune's increment. |

```rust
/// One published tunable parameter and the range it means something over.
pub struct ProbeTunable {
    /// Where the value lives, as `Health.hp`.
    pub path: String,
    /// Source-edit target; absent for runtime-only or unauthored fields. Discovery does not guarantee the expression is a writable literal.
    #[og::optional]
    pub authoredTarget: AuthoredTarget,
    /// The person-facing name.
    #[og::optional]
    pub label: String,
    /// The smallest meaningful value.
    #[og::optional]
    pub min: f32,
    /// The largest meaningful value.
    #[og::optional]
    pub max: f32,
    /// Tune's increment.
    #[og::optional]
    pub step: f32,
}
```

<sub>Module `probe` line 76</sub>
