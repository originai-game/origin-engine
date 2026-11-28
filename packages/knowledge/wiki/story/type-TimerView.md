<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-TimerView"></a>

### `TimerView` (struct)

A node's choice timer.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ticksLeft` | `number` | `0` | — | — | — | Ticks until it runs out. |
| `ticksTotal` | `number` | `0` | — | — | — | Its length in ticks. |
| `defaultChoice` | `number` | `0` | — | — | — | The ChoiceView.index taken when it runs out. |

```rust
/// A node's choice timer.
pub struct TimerView {
    /// Ticks until it runs out.
    pub ticksLeft: u32,
    /// Its length in ticks.
    pub ticksTotal: u32,
    /// The ChoiceView.index taken when it runs out.
    pub defaultChoice: u32,
}
```

<sub>Module `story` line 196</sub>
