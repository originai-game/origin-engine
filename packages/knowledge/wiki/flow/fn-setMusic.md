<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="fn-setMusic"></a>

### `og.flow.setMusic`

Start, crossfade, or stop persistent cross-segment background music with automatic ducking over segment audio. Systems may call it.

```ts
og.flow.setMusic(world: World, flow: Entity, desc?: FlowMusicDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `flow` | `Entity` | no | The flow. |
| `desc` | `FlowMusicDesc` | yes | The sound asset id (empty stops), volume, crossfade seconds, and ducking ratio. |

**Returns** `Result<void>`: Refused for an entity that is no flow.

Binding symbol `og_flow_set_music` · publish builds: kept

```rust
/// Start, crossfade, or stop persistent cross-segment background music with automatic ducking over segment audio. Systems may call it.
#[og::returns("Refused for an entity that is no flow.")]
pub fn setMusic(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
    /// The sound asset id (empty stops), volume, crossfade seconds, and ducking ratio.
    desc: FlowMusicDesc,
) -> Result<Void> {
}
```

<sub>Module `flow` line 579</sub>
