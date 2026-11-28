<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-rig2d"></a>

### `og.load.rig2d`

Load a cooked file.rig2d TS declaration by canonical content ID and its texture, and register it with og.skeleton2d. Authored fields, DragonBones exchange inputs and layered-art rigs cook directly to native data. Loading the same ID again answers the same handles.

```ts
og.load.rig2d(world: World, path: string): Result<Rig2DInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose animation and renderer own it. |
| `path` | `string` | no | The rig's canonical content ID, such as `base/rigs/hero`. |

**Returns** `Result<Rig2DInfo>`: Refused for a content ID not declared in the bundle or a texture it cannot load.

Binding symbol `og_load_rig2d` · publish builds: kept

```rust
/// Load a cooked file.rig2d TS declaration by canonical content ID and its texture, and register it with og.skeleton2d. Authored fields, DragonBones exchange inputs and layered-art rigs cook directly to native data. Loading the same ID again answers the same handles.
#[og::returns("Refused for a content ID not declared in the bundle or a texture it cannot load.")]
pub fn rig2d(
    /// The world whose animation and renderer own it.
    world: World,
    /// The rig's canonical content ID, such as `base/rigs/hero`.
    path: String,
) -> Result<Rig2DInfo> {
}
```

<sub>Module `load` line 744</sub>
