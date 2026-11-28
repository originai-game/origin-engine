<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`timeline`](../timeline.md) · [index](../index.md)

<a id="fn-stop"></a>

### `og.timeline.stop`

Stop at 0: the camera is handed back, its sounds and music stop, its caption and cover go.

Also known as: stop cutscene, end sequence, skip cutscene

```ts
og.timeline.stop(world: World, entity: Entity): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The entity with the og.Timeline. |

**Returns** `Result<void>`: Refused for an entity without og.Timeline.

Binding symbol `og_timeline_stop` · publish builds: kept

```rust
/// Stop at 0: the camera is handed back, its sounds and music stop, its caption and cover go.
#[og::aliases("stop cutscene, end sequence, skip cutscene")]
#[og::returns("Refused for an entity without og.Timeline.")]
pub fn stop(
    /// The world.
    world: World,
    /// The entity with the og.Timeline.
    entity: Entity,
) -> Result<Void> {
}
```

<sub>Module `timeline` line 173</sub>
