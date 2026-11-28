<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="fn-cancelEntity"></a>

### `og.tween.cancelEntity`

Stop every tween of an entity (no events), say before starting a new reaction. A timeline drops its tweens of the entity and plays on.

```ts
og.tween.cancelEntity(world: World, entity: Entity): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The entity. |

**Returns** `number`: How many stopped.

Binding symbol `og_tween_cancel_entity` · publish builds: kept

```rust
/// Stop every tween of an entity (no events), say before starting a new reaction. A timeline drops its tweens of the entity and plays on.
#[og::returns("How many stopped.")]
pub fn cancelEntity(
    /// The world.
    world: World,
    /// The entity.
    entity: Entity,
) -> u32 {
}
```

<sub>Module `tween` line 578</sub>
