<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-gltfData"></a>

### `og.load.gltfData`

Load a glTF 2.0 model from bytes, uncooked, at run time: a .glb, or a .gltf whose buffers and images are data: URIs. Its size, triangles and image headers are checked against the budget at the call; then its images decode off the engine's thread and its primitives convert at tick boundaries. The handle is pending until the model is in place, then ready (world.instantiate spawns it, og.load.gltfInfo describes it) or failed (og.load.error says why).

It reads materials, nodes and scenes, without skins, animations or levels of detail.

Completion is host input, journaled as og.load.imageData's is.

```ts
og.load.gltfData(world: World, name: string, bytes: Uint8Array, desc?: GltfDataDesc): Result<Asset>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that owns the asset. |
| `name` | `string` | no | A name for it in errors and dumps, such as `creations/kite.glb`; its textures are `<name>#tex<n>`. |
| `bytes` | `Uint8Array` | no | The file's bytes. |
| `desc` | `GltfDataDesc` | yes | Its budget. |

**Returns** `Result<Asset>`: The handle (pending), or why it was refused now: over the budget's bytes, triangles or textureSize, not a glTF 2.0, an image that is not a PNG or JPEG, or something the reader refuses by name.

Binding symbol `og_load_gltf_data` · publish builds: kept

```rust
/// Load a glTF 2.0 model from bytes, uncooked, at run time: a .glb, or a .gltf whose buffers and images are data: URIs. Its size, triangles and image headers are checked against the budget at the call; then its images decode off the engine's thread and its primitives convert at tick boundaries. The handle is pending until the model is in place, then ready (world.instantiate spawns it, og.load.gltfInfo describes it) or failed (og.load.error says why).
/// It reads materials, nodes and scenes, without skins, animations or levels of detail.
/// Completion is host input, journaled as og.load.imageData's is.
#[og::returns(
    "The handle (pending), or why it was refused now: over the budget's bytes, triangles or textureSize, not a glTF 2.0, an image that is not a PNG or JPEG, or something the reader refuses by name."
)]
pub fn gltfData(
    /// The world that owns the asset.
    world: World,
    /// A name for it in errors and dumps, such as `creations/kite.glb`; its textures are `<name>#tex<n>`.
    name: String,
    /// The file's bytes.
    bytes: Bytes,
    /// Its budget.
    desc: GltfDataDesc,
) -> Result<Asset> {
}
```

<sub>Module `load` line 920</sub>
