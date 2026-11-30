<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-imageInfo"></a>

### `og.load.imageInfo`

A ready uncooked image's texture and size.

```ts
og.load.imageInfo(world: World, asset: Asset): Result<ImageInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that owns the asset. |
| `asset` | `Asset` | no | A handle og.load.imageData answered. |

**Returns** `Result<ImageInfo>`: Refused while it is pending (say so), when it failed (with its reason) or for another kind of asset.

Binding symbol `og_load_image_info` · publish builds: kept

```rust
/// A ready uncooked image's texture and size.
#[og::returns(
    "Refused while it is pending (say so), when it failed (with its reason) or for another kind of asset."
)]
pub fn imageInfo(
    /// The world that owns the asset.
    world: World,
    /// A handle og.load.imageData answered.
    asset: Asset,
) -> Result<ImageInfo> {
}
```

<sub>Module `load` line 1029</sub>
