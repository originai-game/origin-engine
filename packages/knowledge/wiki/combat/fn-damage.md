<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`combat`](../combat.md) · [index](../index.md)

<a id="fn-damage"></a>

### `og.combat.damage`

Apply damage to a target's og.Health under og.Hurt (i-frames, stagger, knockback), emitting og.Damaged and once og.Died. Systems calling this list og.Health, og.Hurt, og.Damaged and og.Died in writes.

Also known as: deal damage, hurt entity, apply damage, hitscan damage, hazard damage

```ts
og.combat.damage(world: World, desc?: CombatDamageDesc): Result<boolean>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `CombatDamageDesc` | yes | The damage parameters. |

**Returns** `Result<boolean>`: True when damage was taken; false when amount is 0, dead, missing og.Health or invulnerable.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Apply damage to a target's og.Health under og.Hurt (i-frames, stagger, knockback), emitting og.Damaged and once og.Died. Systems calling this list og.Health, og.Hurt, og.Damaged and og.Died in writes.
#[og::aliases("deal damage, hurt entity, apply damage, hitscan damage, hazard damage")]
#[og::host(false)]
#[og::returns("True when damage was taken; false when amount is 0, dead, missing og.Health or invulnerable.")]
pub fn damage(
    /// The world.
    world: World,
    /// The damage parameters.
    desc: CombatDamageDesc,
) -> Result<bool> {
}
```

<sub>Module `combat` line 261</sub>
