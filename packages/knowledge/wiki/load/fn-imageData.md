<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-imageData"></a>

### `og.load.imageData`

Load an image from bytes, uncooked, at run time: a PNG or JPEG a player drew, uploaded or a generator made. Its size, width and height are checked against the budget before it is decoded, off the engine's thread. The handle is pending until the image is in place, then ready (og.load.imageInfo gives its texture) or failed (og.load.error says why).

Completion is host input, applied at a tick boundary and journaled, so a replay puts it in place at the same tick. It is local to each session: an asset's status is not world state and is in no snapshot or hash.

```ts
og.load.imageData(world: World, name: string, bytes: Uint8Array, desc?: ImageDataDesc): Result<Asset>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that owns the asset. |
| `name` | `string` | no | A name for it in errors and dumps, such as `drawings/cat.png`. |
| `bytes` | `Uint8Array` | no | The file's bytes. |
| `desc` | `ImageDataDesc` | yes | How to read it and its budget. |

**Returns** `Result<Asset>`: The handle (pending), or why it was refused now: over the budget's bytes or textureSize, or not a PNG or JPEG.

Binding symbol `og_load_image_data` · publish builds: kept

```rust
/// Load an image from bytes, uncooked, at run time: a PNG or JPEG a player drew, uploaded or a generator made. Its size, width and height are checked against the budget before it is decoded, off the engine's thread. The handle is pending until the image is in place, then ready (og.load.imageInfo gives its texture) or failed (og.load.error says why).
/// Completion is host input, applied at a tick boundary and journaled, so a replay puts it in place at the same tick. It is local to each session: an asset's status is not world state and is in no snapshot or hash.
#[og::returns(
    "The handle (pending), or why it was refused now: over the budget's bytes or textureSize, or not a PNG or JPEG."
)]
pub fn imageData(
    /// The world that owns the asset.
    world: World,
    /// A name for it in errors and dumps, such as `drawings/cat.png`.
    name: String,
    /// The file's bytes.
    bytes: Bytes,
    /// How to read it and its budget.
    desc: ImageDataDesc,
) -> Result<Asset> {
}
```

<sub>Module `load` line 903</sub>
