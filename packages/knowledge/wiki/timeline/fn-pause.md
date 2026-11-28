<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`timeline`](../timeline.md) · [index](../index.md)

<a id="fn-pause"></a>

### `og.timeline.pause`

Hold the entity's og.Timeline where it is (it keeps the camera).

```ts
og.timeline.pause(world: World, entity: Entity): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The entity with the og.Timeline. |

**Returns** `Result<void>`: Refused for an entity without og.Timeline.

Binding symbol `og_timeline_pause` · publish builds: kept

```rust
/// Hold the entity's og.Timeline where it is (it keeps the camera).
#[og::returns("Refused for an entity without og.Timeline.")]
pub fn pause(
    /// The world.
    world: World,
    /// The entity with the og.Timeline.
    entity: Entity,
) -> Result<Void> {
}
```

<sub>Module `timeline` line 151</sub>
