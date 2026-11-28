<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-vfx"></a>

### `og.load.vfx`

Load a composed effect: a `file.vfx` declaration (the og.vfx module's file) or an Effekseer effect (`.efkproj`, `.efkefc`) the cook converts, with every emitter, effect material, model, flipbook sheet and sound it names. Loaded once per path; play it with og.vfx.spawn or an og.Vfx whose asset is the handle.

Also known as: Effekseer, efkproj, efkefc, Effekseer import, import a particle effect

```ts
og.load.vfx(world: World, path: string): Result<VfxAsset>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `path` | `string` | no | The effect's asset id, such as `base/fx/fireball-impact` or `base/fx/slash`. |

**Returns** `Result<VfxAsset>`: Refused for a content ID not declared in the bundle, a file that is not a vfx, or an asset it names that will not load.

Binding symbol `og_load_vfx` · publish builds: kept

```rust
/// Load a composed effect: a `file.vfx` declaration (the og.vfx module's file) or an Effekseer effect (`.efkproj`, `.efkefc`) the cook converts, with every emitter, effect material, model, flipbook sheet and sound it names. Loaded once per path; play it with og.vfx.spawn or an og.Vfx whose asset is the handle.
#[og::aliases("Effekseer, efkproj, efkefc, Effekseer import, import a particle effect")]
#[og::returns(
    "Refused for a content ID not declared in the bundle, a file that is not a vfx, or an asset it names that will not load."
)]
pub fn vfx(
    /// The world.
    world: World,
    /// The effect's asset id, such as `base/fx/fireball-impact` or `base/fx/slash`.
    path: String,
) -> Result<VfxAsset> {
}
```

<sub>Module `load` line 731</sub>
