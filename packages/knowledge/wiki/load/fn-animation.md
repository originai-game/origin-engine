<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-animation"></a>

### `og.load.animation`

Load a cooked glTF's animation (its `<model>#anim` blob: the rig, the clips, the skin and morph streams) and register its skeleton and clips with og.anim. Loading the same model again answers the same handles.

Clips are cooked as f32 samples or, with `animation { compress true }` in the model's import settings, as quantised keys within a tolerance; either way every frame is rebuilt here and the clip plays as f32. Morph targets are cooked sparse.

```ts
og.load.animation(world: World, path: string): Result<Animation>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose animation owns the assets. |
| `path` | `string` | no | The model's asset id, such as `models/walker.glb` (a `#anim` suffix is accepted). |

**Returns** `Result<Animation>`: Refused for an uncooked path, a model the cook wrote no `#anim` blob for (no skins, clips or morph targets), a cook stamp mismatch or an invalid rig.

Binding symbol `og_load_animation` · publish builds: kept

```rust
/// Load a cooked glTF's animation (its `<model>#anim` blob: the rig, the clips, the skin and morph streams) and register its skeleton and clips with og.anim. Loading the same model again answers the same handles.
/// Clips are cooked as f32 samples or, with `animation { compress true }` in the model's import settings, as quantised keys within a tolerance; either way every frame is rebuilt here and the clip plays as f32. Morph targets are cooked sparse.
#[og::returns(
    "Refused for an uncooked path, a model the cook wrote no `#anim` blob for (no skins, clips or morph targets), a cook stamp mismatch or an invalid rig."
)]
pub fn animation(
    /// The world whose animation owns the assets.
    world: World,
    /// The model's asset id, such as `models/walker.glb` (a `#anim` suffix is accepted).
    path: String,
) -> Result<Animation> {
}
```

<sub>Module `load` line 660</sub>
