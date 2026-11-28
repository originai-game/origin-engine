<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`destruction`](../destruction.md) · [index](../index.md)

<a id="fn-explode"></a>

### `og.destruction.explode`

An explosion: damage to every destructible in reach (as og.destruction.damage), then a push outwards to their loose chunks. Applied by og.destruction this tick, as damage. Push other bodies with og.physics.applyImpulse.

Also known as: blast, explosion, shatter, demolish, blow apart

```ts
og.destruction.explode(world: World, desc?: ExplosionDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `ExplosionDesc` | yes | Its centre, reach, damage and push. |

**Returns** `Result<void>`: Refused for a point that is not finite.

Binding symbol `og_destruction_explode` · publish builds: kept

```rust
/// An explosion: damage to every destructible in reach (as og.destruction.damage), then a push outwards to their loose chunks. Applied by og.destruction this tick, as damage. Push other bodies with og.physics.applyImpulse.
#[og::aliases("blast, explosion, shatter, demolish, blow apart")]
#[og::returns("Refused for a point that is not finite.")]
pub fn explode(
    /// The world.
    world: World,
    /// Its centre, reach, damage and push.
    desc: ExplosionDesc,
) -> Result<Void> {
}
```

<sub>Module `destruction` line 348</sub>
