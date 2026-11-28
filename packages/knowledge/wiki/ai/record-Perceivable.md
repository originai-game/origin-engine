<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ai`](../ai.md) · [index](../index.md)

<a id="record-Perceivable"></a>

### `og.Perceivable` (component)

Something agents of other teams can see.

Token `og.Perceivable`, registered under the schema name `og.Perceivable`; its value type is `Perceivable`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `team` | `number` | `1` | — | — | — | Its team (agents of the same team ignore it). |
| `eyeHeight` | `number` | `0` | -10 … 10 | `m` | — | Agents look at a point this far above its position (+y). |

```rust
/// Something agents of other teams can see.
#[og::component]
pub struct Perceivable {
    /// Its team (agents of the same team ignore it).
    #[og::default(1)]
    pub team: u32,
    /// Agents look at a point this far above its position (+y).
    #[og::min(-10)]
    #[og::max(10)]
    #[og::unit(m)]
    pub eyeHeight: f32,
}
```

<sub>Module `ai` line 132</sub>
