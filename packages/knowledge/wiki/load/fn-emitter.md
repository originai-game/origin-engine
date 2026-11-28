<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-emitter"></a>

### `og.load.emitter`

A particle emitter asset for ParticleSystem.emitter, from a cooked `file.particles` declaration: its shape, emission, motion, look, rendering (billboards, meshes or 2D sprites), collision, sub-emitters and events. Every line runs the same in compute and on the CPU path. The textures, texture array, mesh model, effect material and sub-emitters it names are loaded with it (a sub-emitter that fires its parent is refused); while the array's streaming group is not resident its systems draw nothing. Loaded once per path.

```ts
og.load.emitter(world: World, path: string): Result<ParticleEmitter>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns it. |
| `path` | `string` | no | The asset id, such as `base/fx/sparks`. |

**Returns** `Result<ParticleEmitter>`: Refused for a path not in the bundle, or a texture, texture array, model or sub-emitter it cannot load.

Binding symbol `og_load_emitter` · publish builds: kept

```rust
/// A particle emitter asset for ParticleSystem.emitter, from a cooked `file.particles` declaration: its shape, emission, motion, look, rendering (billboards, meshes or 2D sprites), collision, sub-emitters and events. Every line runs the same in compute and on the CPU path. The textures, texture array, mesh model, effect material and sub-emitters it names are loaded with it (a sub-emitter that fires its parent is refused); while the array's streaming group is not resident its systems draw nothing. Loaded once per path.
#[og::returns(
    "Refused for a path not in the bundle, or a texture, texture array, model or sub-emitter it cannot load."
)]
pub fn emitter(
    /// The world whose renderer owns it.
    world: World,
    /// The asset id, such as `base/fx/sparks`.
    path: String,
) -> Result<ParticleEmitter> {
}
```

<sub>Module `load` line 469</sub>
