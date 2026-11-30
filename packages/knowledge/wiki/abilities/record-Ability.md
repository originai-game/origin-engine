<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`abilities`](../abilities.md) · [index](../index.md)

<a id="record-Ability"></a>

### `og.Ability` (component)

Something its owner uses: on a press of `action` (og.input.consume, taken only when it can be used, so an early press waits in the buffer) or by og.abilities.use, it spends a charge and its cost and starts its lock, and og.AbilityUsed is sent. Below maxCharges a charge returns every rechargeTicks. Charges and locks count the ticks time moves (none in a hit stop).

Also known as: skill, spell, cooldown, charges, ability slot, mana cost, Unreal GAS ability, special move

Token `og.Ability`, registered under the schema name `og.Ability`; its value type is `Ability`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `owner` | `Entity` | `0` | — | — | — | Who uses it, as og.AbilityUsed reports; 0 uses its og.Parent entity, else the ability itself. |
| `action` | `string` | `""` | — | — | `str(32)`: at most 32 bytes of UTF-8 | The input action that uses it; empty: only og.abilities.use. |
| `maxCharges` | `number` | `0` | ≥ 0 | — | tunable | The charges it holds at most; 0 is never used. |
| `charges` | `number` | `0` | — | — | — | The charges it has: give its first ones when it is inserted; written as it is used and recharged. |
| `rechargeTicks` | `number` | `0` | ≥ 0 | `ticks` | tunable | Ticks for one charge to return while below maxCharges; 0 returns none. |
| `rechargedTicks` | `number` | `0` | — | `ticks` | read only | Written: ticks the next charge has recharged so far (0 when full). |
| `lockTicks` | `number` | `0` | ≥ 0 | `ticks` | tunable | Ticks after a use before it can be used again, whatever its charges; 0 locks nothing. |
| `lockLeftTicks` | `number` | `0` | — | `ticks` | read only | Written: ticks of its lock left. |
| `pool` | `Entity` | `0` | — | — | — | The og.Stat a use takes `cost` from (its base: mana, stamina, ammo); 0 costs nothing. |
| `cost` | `number` | `0` | ≥ 0 | — | tunable | What a use takes from the pool's base; a pool whose value is under it refuses the use. |

```rust
/// Something its owner uses: on a press of `action` (og.input.consume, taken only when it can be used, so an early press waits in the buffer) or by og.abilities.use, it spends a charge and its cost and starts its lock, and og.AbilityUsed is sent. Below maxCharges a charge returns every rechargeTicks. Charges and locks count the ticks time moves (none in a hit stop).
#[og::aliases(
    "skill, spell, cooldown, charges, ability slot, mana cost, Unreal GAS ability, special move"
)]
#[og::component]
pub struct Ability {
    /// Who uses it, as og.AbilityUsed reports; 0 uses its og.Parent entity, else the ability itself.
    pub owner: Entity,
    /// The input action that uses it; empty: only og.abilities.use.
    pub action: str<32>,
    /// The charges it holds at most; 0 is never used.
    #[og::min(0)]
    #[og::tunable]
    pub maxCharges: u32,
    /// The charges it has: give its first ones when it is inserted; written as it is used and recharged.
    pub charges: u32,
    /// Ticks for one charge to return while below maxCharges; 0 returns none.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub rechargeTicks: u32,
    /// Written: ticks the next charge has recharged so far (0 when full).
    #[og::unit(ticks)]
    #[og::readonly]
    pub rechargedTicks: u32,
    /// Ticks after a use before it can be used again, whatever its charges; 0 locks nothing.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub lockTicks: u32,
    /// Written: ticks of its lock left.
    #[og::unit(ticks)]
    #[og::readonly]
    pub lockLeftTicks: u32,
    /// The og.Stat a use takes `cost` from (its base: mana, stamina, ammo); 0 costs nothing.
    pub pool: Entity,
    /// What a use takes from the pool's base; a pool whose value is under it refuses the use.
    #[og::min(0)]
    #[og::tunable]
    pub cost: f32,
}
```

<sub>Module `abilities` line 32</sub>
