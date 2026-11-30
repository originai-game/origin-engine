<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-dataJson"></a>

### `og.load.dataJson`

The value of a ready og.load.data file read as `json`.

```ts
og.load.dataJson(world: World, asset: Asset): Result<WireValue>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that owns the asset. |
| `asset` | `Asset` | no | A handle og.load.data answered. |

**Returns** `Result<WireValue>`: Refused while it is pending, when it failed (with its reason), when read as `bytes`, or for another kind of asset.

Binding symbol `og_load_data_json` · publish builds: kept

```rust
/// The value of a ready og.load.data file read as `json`.
#[og::returns(
    "Refused while it is pending, when it failed (with its reason), when read as `bytes`, or for another kind of asset."
)]
pub fn dataJson(
    /// The world that owns the asset.
    world: World,
    /// A handle og.load.data answered.
    asset: Asset,
) -> Result<WireValue> {
}
```

<sub>Module `load` line 968</sub>
