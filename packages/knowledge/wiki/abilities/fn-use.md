<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`abilities`](../abilities.md) · [index](../index.md)

<a id="fn-use"></a>

### `og.abilities.use`

Use an ability now: a charge, its lock and its cost, then og.AbilityUsed. A system that calls this lists og.Ability, og.Stat and og.AbilityUsed in its writes.

Also known as: cast, activate ability, trigger skill

```ts
og.abilities.use(world: World, ability: Entity): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `ability` | `Entity` | no | The og.Ability. |

**Returns** `Result<void>`: Refused, changing nothing, without a charge, while locked or when its pool holds less than its cost, naming which.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Use an ability now: a charge, its lock and its cost, then og.AbilityUsed. A system that calls this lists og.Ability, og.Stat and og.AbilityUsed in its writes.
#[og::aliases("cast, activate ability, trigger skill")]
#[og::host(false)]
#[og::returns(
    "Refused, changing nothing, without a charge, while locked or when its pool holds less than its cost, naming which."
)]
pub fn r#use(
    /// The world.
    world: World,
    /// The og.Ability.
    ability: Entity,
) -> Result<Void> {
}
```

<sub>Module `abilities` line 162</sub>
