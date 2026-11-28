<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-bundleInfo"></a>

### `og.load.bundleInfo`

What an open bundle holds.

```ts
og.load.bundleInfo(world: World, asset: Asset): Result<BundleInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that owns the asset. |
| `asset` | `Asset` | no | A bundle handle; the game's own bundle is og.load.bundle's first answer, also given by `defaultBundle`. |

**Returns** `Result<BundleInfo>`: Refused for a pending, failed or non-bundle asset.

Binding symbol `og_load_bundle_info` · publish builds: kept

```rust
/// What an open bundle holds.
#[og::returns("Refused for a pending, failed or non-bundle asset.")]
pub fn bundleInfo(
    /// The world that owns the asset.
    world: World,
    /// A bundle handle; the game's own bundle is og.load.bundle's first answer, also given by `defaultBundle`.
    asset: Asset,
) -> Result<BundleInfo> {
}
```

<sub>Module `load` line 265</sub>
