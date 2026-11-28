<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-defaultBundle"></a>

### `og.load.defaultBundle`

The game's own bundle, opened before the first tick from `cooked/`.

```ts
og.load.defaultBundle(world: World): Result<Asset>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that owns the asset. |

**Returns** `Result<Asset>`: Refused when cooked/ was missing or unreadable; the reason names the path. Dev, run, build and test prepare content automatically.

Binding symbol `og_load_default_bundle` · publish builds: kept

```rust
/// The game's own bundle, opened before the first tick from `cooked/`.
#[og::returns(
    "Refused when cooked/ was missing or unreadable; the reason names the path. Dev, run, build and test prepare content automatically."
)]
pub fn defaultBundle(
    /// The world that owns the asset.
    world: World,
) -> Result<Asset> {
}
```

<sub>Module `load` line 301</sub>
