<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`combat`](../combat.md) · [index](../index.md)

<a id="record-Projectile"></a>

### `og.Projectile` (component)

A shot's damage beside its og.HitVolume, without an og.Attack: leave the volume's `owner` 0 so each shot strikes a target once. Optional `velocity`, `gravity` and `lifetimeTicks` are integrated by og.projectiles (zero does nothing); `stopOnCollider` despawns on solid walls without counting pierce.

Also known as: bullet, shot, missile, bullet damage, piercing shot, shmup bullet, Unity projectile, Godot bullet Area2D

Token `og.Projectile`, registered under the schema name `og.Projectile`; its value type is `Projectile`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `damage` | `number` | `0` | ≥ 0 | — | tunable | What each strike takes from the target's og.Health; 0 takes nothing, and is never spent. |
| `shooter` | `Entity` | `0` | — | — | may name a despawned entity | Who fired it: og.Damaged.source and og.Died.source (the projectile itself when 0), and never struck by it. It may be despawned while its shots fly (an enemy killed with its bullets in the air): they keep striking, and the events name it as it was. |
| `pierce` | `number` | `0` | ≥ 0 | — | tunable | Strikes that take damage before it is spent: 1 for a bullet that stops at the first it hurts, 0 for one never spent (a beam). |
| `struck` | `number` | `0` | — | — | read only | Written: its strikes that took damage. |
| `velocity` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `mps` | — | World velocity integrated each moving tick by og.projectiles; zero leaves motion to the game. |
| `gravity` | `number` | `0` | — | `mps2` | tunable | Downward acceleration on velocity.y each moving tick; 0 applies none. |
| `lifetimeTicks` | `number` | `0` | ≥ 0 | `ticks` | tunable | Moving ticks before og.projectiles despawns it; 0 never expires. |
| `stopOnCollider` | `boolean` | `false` | — | — | — | Despawn on striking a solid collider (og.HitEvent.hurt == 0) without counting pierce. |
| `ageTicks` | `number` | `0` | — | `ticks` | read only | Written: moving ticks elapsed while lifetimeTicks > 0. |

```rust
/// A shot's damage beside its og.HitVolume, without an og.Attack: leave the volume's `owner` 0 so each shot strikes a target once. Optional `velocity`, `gravity` and `lifetimeTicks` are integrated by og.projectiles (zero does nothing); `stopOnCollider` despawns on solid walls without counting pierce.
#[og::aliases(
    "bullet, shot, missile, bullet damage, piercing shot, shmup bullet, Unity projectile, Godot bullet Area2D"
)]
#[og::component]
pub struct Projectile {
    /// What each strike takes from the target's og.Health; 0 takes nothing, and is never spent.
    #[og::min(0)]
    #[og::tunable]
    pub damage: f32,
    /// Who fired it: og.Damaged.source and og.Died.source (the projectile itself when 0), and never struck by it. It may be despawned while its shots fly (an enemy killed with its bullets in the air): they keep striking, and the events name it as it was.
    #[og::weak]
    pub shooter: Entity,
    /// Strikes that take damage before it is spent: 1 for a bullet that stops at the first it hurts, 0 for one never spent (a beam).
    #[og::min(0)]
    #[og::tunable]
    pub pierce: u32,
    /// Written: its strikes that took damage.
    #[og::readonly]
    pub struck: u32,
    /// World velocity integrated each moving tick by og.projectiles; zero leaves motion to the game.
    #[og::unit(mps)]
    pub velocity: Vector3,
    /// Downward acceleration on velocity.y each moving tick; 0 applies none.
    #[og::unit(mps2)]
    #[og::tunable]
    pub gravity: f32,
    /// Moving ticks before og.projectiles despawns it; 0 never expires.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub lifetimeTicks: u32,
    /// Despawn on striking a solid collider (og.HitEvent.hurt == 0) without counting pierce.
    pub stopOnCollider: bool,
    /// Written: moving ticks elapsed while lifetimeTicks > 0.
    #[og::unit(ticks)]
    #[og::readonly]
    pub ageTicks: u32,
}
```

<sub>Module `combat` line 101</sub>
