<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`play`](../play.md) · [index](../index.md)

<a id="record-HitEvent"></a>

### `og.HitEvent` (event)

A hit volume struck a target for the first time in its owner's swing, sent the tick it met it, in hit volume entity order, then where along its sweep, then target. A fact: what it does (damage, a stagger, a spark) is the game's.

Also known as: hit detected, on hit, attack landed, OnTriggerEnter hitbox

Token `og.HitEvent`, registered under the schema name `og.HitEvent`; its value type is `HitEvent`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `volume` | `Entity` | `0` | — | — | — | The og.HitVolume's entity. |
| `owner` | `Entity` | `0` | — | — | — | Its owner (og.HitVolume.owner, or the volume when that is 0). |
| `swing` | `number` | `0` | — | — | — | Its swing. |
| `target` | `Entity` | `0` | — | — | — | Who was struck: the og.HurtVolume's owner, or the collider's entity. |
| `hurt` | `Entity` | `0` | — | — | — | The og.HurtVolume met first; 0 for a collider. |
| `point` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `world` | Where they met, on the target's surface (inside it when the volume's core is). |
| `normal` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | The direction from the target towards the volume there: a knockback's, a spark's. |

```rust
/// A hit volume struck a target for the first time in its owner's swing, sent the tick it met it, in hit volume entity order, then where along its sweep, then target. A fact: what it does (damage, a stagger, a spark) is the game's.
#[og::aliases("hit detected, on hit, attack landed, OnTriggerEnter hitbox")]
#[og::event]
pub struct HitEvent {
    /// The og.HitVolume's entity.
    pub volume: Entity,
    /// Its owner (og.HitVolume.owner, or the volume when that is 0).
    pub owner: Entity,
    /// Its swing.
    pub swing: u32,
    /// Who was struck: the og.HurtVolume's owner, or the collider's entity.
    pub target: Entity,
    /// The og.HurtVolume met first; 0 for a collider.
    pub hurt: Entity,
    /// Where they met, on the target's surface (inside it when the volume's core is).
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
    /// The direction from the target towards the volume there: a knockback's, a spark's.
    pub normal: Vector3,
}
```

<sub>Module `play` line 107</sub>
