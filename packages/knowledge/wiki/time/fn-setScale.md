<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`time`](../time.md) · [index](../index.md)

<a id="fn-setScale"></a>

### `og.time.setScale`

Set the global time scale (slow motion): physics, og.anim, flipbooks and tweens advance by dt * scale from the system after the call; systems may call it.

Also known as: slow motion, bullet time, time scale, Unity Time.timeScale, Godot Engine.time_scale, pause

```ts
og.time.setScale(world: World, scale: number): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `scale` | `number` | no | 0 to 10: 1 is normal speed. |

**Returns** `Result<void>`: Refused outside 0..10.

Binding symbol `og_time_set_scale` · publish builds: kept

```rust
/// Set the global time scale (slow motion): physics, og.anim, flipbooks and tweens advance by dt * scale from the system after the call; systems may call it.
#[og::aliases(
    "slow motion, bullet time, time scale, Unity Time.timeScale, Godot Engine.time_scale, pause"
)]
#[og::returns("Refused outside 0..10.")]
pub fn setScale(
    /// The world.
    world: World,
    /// 0 to 10: 1 is normal speed.
    scale: f32,
) -> Result<Void> {
}
```

<sub>Module `time` line 60</sub>
