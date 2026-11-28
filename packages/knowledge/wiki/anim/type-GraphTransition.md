<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-GraphTransition"></a>

### `GraphTransition` (struct)

A prioritized transition; requires at least one condition or exit.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `from` | `string` | `""` | — | — | optional | Source state; omitted means any state except the target. |
| `to` | `string` | `""` | — | — | — | Target state. |
| `conditions` | `readonly GraphCondition[]` | `[]` | — | — | optional | All must hold; omitted means no parameter conditions. |
| `exit` | `number` | `0` | — | — | optional | Minimum source phase in cycles, nonnegative. |
| `fade` | `number` | `0` | — | — | optional | Nonnegative cross-fade seconds; omitted is 0.2. |
| `interrupt` | `GraphInterrupt` | `"any"` | — | — | optional | Fade interruption policy; omitted is any. |

```rust
/// A prioritized transition; requires at least one condition or exit.
pub struct GraphTransition {
    /// Source state; omitted means any state except the target.
    #[og::optional]
    pub from: String,
    /// Target state.
    pub to: String,
    /// All must hold; omitted means no parameter conditions.
    #[og::optional]
    pub conditions: List<GraphCondition>,
    /// Minimum source phase in cycles, nonnegative.
    #[og::optional]
    pub exit: f32,
    /// Nonnegative cross-fade seconds; omitted is 0.2.
    #[og::optional]
    pub fade: f32,
    /// Fade interruption policy; omitted is any.
    #[og::optional]
    pub interrupt: GraphInterrupt,
}
```

<sub>Module `anim` line 868</sub>
