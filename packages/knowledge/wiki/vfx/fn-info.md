<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`vfx`](../vfx.md) · [index](../index.md)

<a id="fn-info"></a>

### `og.vfx.info`

What a loaded composed effect holds.

```ts
og.vfx.info(world: World, asset: VfxAsset): Result<VfxInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `asset` | `VfxAsset` | no | The effect. |

**Returns** `Result<VfxInfo>`: Refused for an effect not loaded in this world.

Binding symbol `og_vfx_info` · publish builds: kept

```rust
/// What a loaded composed effect holds.
#[og::returns("Refused for an effect not loaded in this world.")]
pub fn info(
    /// The world.
    world: World,
    /// The effect.
    asset: VfxAsset,
) -> Result<VfxInfo> {
}
```

<sub>Module `vfx` line 137</sub>
