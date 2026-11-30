<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`combat`](../combat.md) · [index](../index.md)

<a id="fn-heal"></a>

### `og.combat.heal`

Restore health to a target's og.Health, clamped to og.Health.max when max > 0. Systems calling this list og.Health in writes.

Also known as: heal entity, restore health, revive

```ts
og.combat.heal(world: World, desc?: HealDesc): Result<number>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `HealDesc` | yes | The heal parameters. |

**Returns** `Result<number>`: Health actually restored (0 when dead without revive, missing og.Health, or already at max).

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Restore health to a target's og.Health, clamped to og.Health.max when max > 0. Systems calling this list og.Health in writes.
#[og::aliases("heal entity, restore health, revive")]
#[og::host(false)]
#[og::returns("Health actually restored (0 when dead without revive, missing og.Health, or already at max).")]
pub fn heal(
    /// The world.
    world: World,
    /// The heal parameters.
    desc: HealDesc,
) -> Result<f32> {
}
```

<sub>Module `combat` line 273</sub>
