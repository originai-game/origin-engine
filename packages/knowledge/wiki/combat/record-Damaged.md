<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`combat`](../combat.md) · [index](../index.md)

<a id="record-Damaged"></a>

### `og.Damaged` (event)

A hit took damage from a target's og.Health: sent by og.systems.combat the tick it read the og.HitEvent, in event order.

Also known as: on damage, took damage, hit landed, damage event, damage number

Token `og.Damaged`, registered under the schema name `og.Damaged`; its value type is `Damaged`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `target` | `Entity` | `0` | — | — | — | The entity with the og.Health. |
| `source` | `Entity` | `0` | — | — | — | The attacker (og.HitEvent.owner), or the og.Projectile's shooter. |
| `move` | `Entity` | `0` | — | — | — | The og.AttackMove whose swing it was; 0 for an og.Projectile. |
| `swing` | `number` | `0` | — | — | — | The attacker's swing (og.HitEvent.swing). |
| `amount` | `number` | `0` | — | — | — | The damage taken (the move's or the projectile's, whatever was left). |
| `health` | `number` | `0` | — | — | — | What the target has left. |
| `point` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `world` | Where they met (og.HitEvent.point). |
| `knockback` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `mps` | — | og.Hurt.knockback along the hit, away from the volume: zero without og.Hurt or a knockback. |

```rust
/// A hit took damage from a target's og.Health: sent by og.systems.combat the tick it read the og.HitEvent, in event order.
#[og::aliases("on damage, took damage, hit landed, damage event, damage number")]
#[og::event]
pub struct Damaged {
    /// The entity with the og.Health.
    pub target: Entity,
    /// The attacker (og.HitEvent.owner), or the og.Projectile's shooter.
    pub source: Entity,
    /// The og.AttackMove whose swing it was; 0 for an og.Projectile.
    pub r#move: Entity,
    /// The attacker's swing (og.HitEvent.swing).
    pub swing: u32,
    /// The damage taken (the move's or the projectile's, whatever was left).
    pub amount: f32,
    /// What the target has left.
    pub health: f32,
    /// Where they met (og.HitEvent.point).
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
    /// og.Hurt.knockback along the hit, away from the volume: zero without og.Hurt or a knockback.
    #[og::unit(mps)]
    pub knockback: Vector3,
}
```

<sub>Module `combat` line 162</sub>
