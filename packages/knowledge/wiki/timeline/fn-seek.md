<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`timeline`](../timeline.md) · [index](../index.md)

<a id="fn-seek"></a>

### `og.timeline.seek`

Jump to a time: this tick evaluates every track there exactly as playing to it would, without sending the markers or running the events passed (except `retroactive` ones).

```ts
og.timeline.seek(world: World, entity: Entity, time: number): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The entity with the og.Timeline. |
| `time` | `number` | no | Seconds, 0 to the duration. |

**Returns** `Result<void>`: Refused for an entity without og.Timeline or a time outside 0 to its duration.

Binding symbol `og_timeline_seek` · publish builds: kept

```rust
/// Jump to a time: this tick evaluates every track there exactly as playing to it would, without sending the markers or running the events passed (except `retroactive` ones).
#[og::returns("Refused for an entity without og.Timeline or a time outside 0 to its duration.")]
pub fn seek(
    /// The world.
    world: World,
    /// The entity with the og.Timeline.
    entity: Entity,
    /// Seconds, 0 to the duration.
    time: f32,
) -> Result<Void> {
}
```

<sub>Module `timeline` line 161</sub>
