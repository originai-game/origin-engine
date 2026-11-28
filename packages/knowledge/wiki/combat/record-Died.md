<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`combat`](../combat.md) · [index](../index.md)

<a id="record-Died"></a>

### `og.Died` (event)

A target's og.Health reached 0: sent once, the tick the hit was read (og.Health.dead is set).

Also known as: on death, killed, health reached zero, death event

Token `og.Died`, registered under the schema name `og.Died`; its value type is `Died`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The entity with the og.Health. |
| `source` | `Entity` | `0` | — | — | — | The attacker whose hit it was, or the og.Projectile's shooter. |

```rust
/// A target's og.Health reached 0: sent once, the tick the hit was read (og.Health.dead is set).
#[og::aliases("on death, killed, health reached zero, death event")]
#[og::event]
pub struct Died {
    /// The entity with the og.Health.
    pub entity: Entity,
    /// The attacker whose hit it was, or the og.Projectile's shooter.
    pub source: Entity,
}
```

<sub>Module `combat` line 187</sub>
