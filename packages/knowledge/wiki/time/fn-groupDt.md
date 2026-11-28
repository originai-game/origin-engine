<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`time`](../time.md) · [index](../index.md)

<a id="fn-groupDt"></a>

### `og.time.groupDt`

This tick's scaled length for an entity: scaledDt times its time group's scale (scaledDt for an entity in no group). Move an entity's own gameplay by it so a slowed group slows everything it does.

```ts
og.time.groupDt(world: World, entity: Entity): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The entity. |

**Returns** `number`.

Binding symbol `og_time_group_dt` · publish builds: kept

```rust
/// This tick's scaled length for an entity: scaledDt times its time group's scale (scaledDt for an entity in no group). Move an entity's own gameplay by it so a slowed group slows everything it does.
pub fn groupDt(
    /// The world.
    world: World,
    /// The entity.
    entity: Entity,
) -> f32 {
}
```

<sub>Module `time` line 99</sub>
