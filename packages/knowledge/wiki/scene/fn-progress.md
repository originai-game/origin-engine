<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`scene`](../scene.md) · [index](../index.md)

<a id="fn-progress"></a>

### `og.scene.progress`

How far the scene's streaming groups have arrived and whether it is prepared: answered at once from what the host has received, for a loading screen's bar. Natively a group is read at the tick boundary it is admitted, so it goes from 0 to 1.

```ts
og.scene.progress(world: World, scene: string): Result<ScenePreload>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `scene` | `string` | no | A GameDesc.scenes name or the scene's asset id. |

**Returns** `Result<ScenePreload>`: Refused for a scene that is not a GameDesc.scenes name or a cooked scene.

Binding symbol `og_scene_progress` · publish builds: kept

```rust
/// How far the scene's streaming groups have arrived and whether it is prepared: answered at once from what the host has received, for a loading screen's bar. Natively a group is read at the tick boundary it is admitted, so it goes from 0 to 1.
#[og::returns("Refused for a scene that is not a GameDesc.scenes name or a cooked scene.")]
pub fn progress(
    /// The world.
    world: World,
    /// A GameDesc.scenes name or the scene's asset id.
    scene: String,
) -> Result<ScenePreload> {
}
```

<sub>Module `scene` line 76</sub>
