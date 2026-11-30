<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-dataBytes"></a>

### `og.load.dataBytes`

The bytes of a ready og.load.data file read as `bytes`.

```ts
og.load.dataBytes(world: World, asset: Asset): Result<Uint8Array>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that owns the asset. |
| `asset` | `Asset` | no | A handle og.load.data answered. |

**Returns** `Result<Uint8Array>`: Refused while it is pending, when it failed (with its reason), when read as `json`, or for another kind of asset.

Binding symbol `og_load_data_bytes` · publish builds: kept

```rust
/// The bytes of a ready og.load.data file read as `bytes`.
#[og::returns(
    "Refused while it is pending, when it failed (with its reason), when read as `json`, or for another kind of asset."
)]
pub fn dataBytes(
    /// The world that owns the asset.
    world: World,
    /// A handle og.load.data answered.
    asset: Asset,
) -> Result<Bytes> {
}
```

<sub>Module `load` line 980</sub>
