<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`combat`](../combat.md) · [index](../index.md)

<a id="record-Health"></a>

### `og.Health` (component)

What a target has left. og.systems.combat takes a hit's damage from `value` (never below 0) and sets `dead` when it reaches 0, sending og.Died once; it never heals. A dead target takes no more damage.

Also known as: hit points, HP, life, health bar value, damageable

Token `og.Health`, registered under the schema name `og.Health`; its value type is `Health`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `value` | `number` | `0` | ≥ 0 | — | tunable | What is left. |
| `dead` | `boolean` | `false` | — | — | — | Set when `value` reached 0; write false (and a value) to revive it. |

```rust
/// What a target has left. og.systems.combat takes a hit's damage from `value` (never below 0) and sets `dead` when it reaches 0, sending og.Died once; it never heals. A dead target takes no more damage.
#[og::aliases("hit points, HP, life, health bar value, damageable")]
#[og::component]
pub struct Health {
    /// What is left.
    #[og::min(0)]
    #[og::tunable]
    pub value: f32,
    /// Set when `value` reached 0; write false (and a value) to revive it.
    pub dead: bool,
}
```

<sub>Module `combat` line 123</sub>
