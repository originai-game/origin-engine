<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-GraphCondition"></a>

### `GraphCondition` (struct)

A transition's parameter comparison; all its conditions must hold.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `param` | `string` | `""` | — | — | — | Declared parameter name. |
| `op` | `GraphComparison` | `"gt"` | — | — | — | Comparison. |
| `value` | `number` | `0` | — | — | — | Finite comparison value. |

```rust
/// A transition's parameter comparison; all its conditions must hold.
pub struct GraphCondition {
    /// Declared parameter name.
    pub param: String,
    /// Comparison.
    pub op: GraphComparison,
    /// Finite comparison value.
    pub value: f32,
}
```

<sub>Module `anim` line 858</sub>
