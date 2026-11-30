<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`combat`](../combat.md) · [index](../index.md)

<a id="type-HealDesc"></a>

### `HealDesc` (desc struct)

Parameters for og.combat.heal.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `target` | `Entity` | `0` | — | — | — | The target carrying og.Health. |
| `amount` | `number` | `0` | ≥ 0 | — | — | Health to restore; 0 does nothing. |
| `revive` | `boolean` | `false` | — | — | — | Clear og.Health.dead and revive a dead target when true. |

```rust
/// Parameters for og.combat.heal.
#[og::desc]
pub struct HealDesc {
    /// The target carrying og.Health.
    pub target: Entity,
    /// Health to restore; 0 does nothing.
    #[og::min(0)]
    pub amount: f32,
    /// Clear og.Health.dead and revive a dead target when true.
    pub revive: bool,
}
```

<sub>Module `combat` line 249</sub>
