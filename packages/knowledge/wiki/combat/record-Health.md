<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`combat`](../combat.md) · [index](../index.md)

<a id="record-Health"></a>

### `og.Health` (component)

What a target has left. og.systems.combat and og.combat.damage subtract from `value` (never below 0) and set `dead` at 0, sending og.Died once; og.combat.heal restores up to `max` when max > 0.

Also known as: hit points, HP, life, health bar value, damageable

Token `og.Health`, registered under the schema name `og.Health`; its value type is `Health`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `value` | `number` | `0` | ≥ 0 | — | tunable | What is left. |
| `max` | `number` | `0` | ≥ 0 | — | tunable | Upper bound for og.combat.heal; 0 leaves healing uncapped. |
| `dead` | `boolean` | `false` | — | — | — | Set when `value` reached 0; write false (and a value) or call og.combat.heal with revive to revive it. |

```rust
/// What a target has left. og.systems.combat and og.combat.damage subtract from `value` (never below 0) and set `dead` at 0, sending og.Died once; og.combat.heal restores up to `max` when max > 0.
#[og::aliases("hit points, HP, life, health bar value, damageable")]
#[og::component]
pub struct Health {
    /// What is left.
    #[og::min(0)]
    #[og::tunable]
    pub value: f32,
    /// Upper bound for og.combat.heal; 0 leaves healing uncapped.
    #[og::min(0)]
    #[og::tunable]
    pub max: f32,
    /// Set when `value` reached 0; write false (and a value) or call og.combat.heal with revive to revive it.
    pub dead: bool,
}
```

<sub>Module `combat` line 141</sub>
