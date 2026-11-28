<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`vfx`](../vfx.md) · [index](../index.md)

<a id="fn-spawn"></a>

### `og.vfx.spawn`

Play a composed effect now: a new entity with og.Transform (at the desc's position and rotation, a child of its parent when it has one) and og.Vfx started at this tick (world.tick). A system calling it writes og.Transform, og.Vfx and, with a parent, og.Parent. The entity despawns when the effect ends (og.Vfx.despawn).

Also known as: play effect, spawn particle effect, play vfx, spawn effect at, Unity Instantiate particle prefab, Unreal SpawnSystemAtLocation, SpawnSystemAttached, Godot GPUParticles3D restart, Effekseer play

```ts
og.vfx.spawn(world: World, desc?: VfxSpawnDesc): Result<Entity>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `VfxSpawnDesc` | yes | The effect and where. |

**Returns** `Result<Entity>`: Refused for an asset not loaded in this world, a dead parent or more than 4 params.

Binding symbol `og_vfx_spawn` · publish builds: kept

```rust
/// Play a composed effect now: a new entity with og.Transform (at the desc's position and rotation, a child of its parent when it has one) and og.Vfx started at this tick (world.tick). A system calling it writes og.Transform, og.Vfx and, with a parent, og.Parent. The entity despawns when the effect ends (og.Vfx.despawn).
#[og::aliases(
    "play effect, spawn particle effect, play vfx, spawn effect at, Unity Instantiate particle prefab, Unreal SpawnSystemAtLocation, SpawnSystemAttached, Godot GPUParticles3D restart, Effekseer play"
)]
#[og::returns(
    "Refused for an asset not loaded in this world, a dead parent or more than 4 params."
)]
pub fn spawn(
    /// The world.
    world: World,
    /// The effect and where.
    desc: VfxSpawnDesc,
) -> Result<Entity> {
}
```

<sub>Module `vfx` line 122</sub>
