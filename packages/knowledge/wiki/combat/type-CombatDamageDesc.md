<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`combat`](../combat.md) · [index](../index.md)

<a id="type-CombatDamageDesc"></a>

### `CombatDamageDesc` (desc struct)

Parameters for og.combat.damage.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `target` | `Entity` | `0` | — | — | — | The target carrying og.Health. |
| `amount` | `number` | `0` | ≥ 0 | — | — | Damage to subtract; 0 does nothing. |
| `source` | `Entity` | `0` | — | — | — | Source reported on og.Damaged and og.Died; 0 for none. |
| `move` | `Entity` | `0` | — | — | — | Optional og.AttackMove; 0 for hitscan, hazard or scripted damage. |
| `swing` | `number` | `0` | — | — | — | Optional swing counter; 0 for non-swing damage. |
| `point` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | World impact point reported on og.Damaged.point. |
| `normal` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Normal from target towards impact (og.Hurt.knockback pushes opposite it); zero applies no knockback. |
| `bypassInvulnerability` | `boolean` | `false` | — | — | — | Ignore og.Hurt.invulnerableUntil when true. |

```rust
/// Parameters for og.combat.damage.
#[og::desc]
pub struct CombatDamageDesc {
    /// The target carrying og.Health.
    pub target: Entity,
    /// Damage to subtract; 0 does nothing.
    #[og::min(0)]
    pub amount: f32,
    /// Source reported on og.Damaged and og.Died; 0 for none.
    pub source: Entity,
    /// Optional og.AttackMove; 0 for hitscan, hazard or scripted damage.
    pub r#move: Entity,
    /// Optional swing counter; 0 for non-swing damage.
    pub swing: u32,
    /// World impact point reported on og.Damaged.point.
    #[og::unit(m)]
    pub point: Vector3,
    /// Normal from target towards impact (og.Hurt.knockback pushes opposite it); zero applies no knockback.
    pub normal: Vector3,
    /// Ignore og.Hurt.invulnerableUntil when true.
    pub bypassInvulnerability: bool,
}
```

<sub>Module `combat` line 226</sub>
