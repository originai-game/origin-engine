<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-environmentInfo"></a>

### `og.load.environmentInfo`

A ready uncooked environment's map and sizes.

```ts
og.load.environmentInfo(world: World, asset: Asset): Result<EnvironmentInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that owns the asset. |
| `asset` | `Asset` | no | A handle og.load.environmentData answered. |

**Returns** `Result<EnvironmentInfo>`: Refused while it is pending (say so), when it failed (with its reason) or for another kind of asset.

Binding symbol `og_load_environment_info` · publish builds: kept

```rust
/// A ready uncooked environment's map and sizes.
#[og::returns(
    "Refused while it is pending (say so), when it failed (with its reason) or for another kind of asset."
)]
pub fn environmentInfo(
    /// The world that owns the asset.
    world: World,
    /// A handle og.load.environmentData answered.
    asset: Asset,
) -> Result<EnvironmentInfo> {
}
```

<sub>Module `load` line 1005</sub>
