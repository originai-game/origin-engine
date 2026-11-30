<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-effect"></a>

### `og.load.effect`

An effect material for og.Trail.effect and og.Beam.effect, from a cooked `file.effect` declaration (referenced by emitters and composed effects): its textures, UV motion, erosion, fresnel and hook shader, loaded with it. Loaded once per path.

```ts
og.load.effect(world: World, path: string): Result<EffectMaterial>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns it. |
| `path` | `string` | no | The asset id, such as `base/fx/slash`. |

**Returns** `Result<EffectMaterial>`: Refused for a path not in the bundle, not an effect, or a texture or shader it cannot load.

Binding symbol `og_load_effect` · publish builds: kept

```rust
/// An effect material for og.Trail.effect and og.Beam.effect, from a cooked `file.effect` declaration (referenced by emitters and composed effects): its textures, UV motion, erosion, fresnel and hook shader, loaded with it. Loaded once per path.
#[og::returns(
    "Refused for a path not in the bundle, not an effect, or a texture or shader it cannot load."
)]
pub fn effect(
    /// The world whose renderer owns it.
    world: World,
    /// The asset id, such as `base/fx/slash`.
    path: String,
) -> Result<EffectMaterial> {
}
```

<sub>Module `load` line 489</sub>
