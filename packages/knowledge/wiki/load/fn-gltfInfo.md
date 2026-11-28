<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-gltfInfo"></a>

### `og.load.gltfInfo`

What a ready glTF holds.

```ts
og.load.gltfInfo(world: World, asset: Asset): Result<GltfInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that owns the asset. |
| `asset` | `Asset` | no | A ready glTF handle. |

**Returns** `Result<GltfInfo>`: Refused for a pending, failed or non-glTF asset.

Binding symbol `og_load_gltf_info` · publish builds: kept

```rust
/// What a ready glTF holds.
#[og::returns("Refused for a pending, failed or non-glTF asset.")]
pub fn gltfInfo(
    /// The world that owns the asset.
    world: World,
    /// A ready glTF handle.
    asset: Asset,
) -> Result<GltfInfo> {
}
```

<sub>Module `load` line 630</sub>
