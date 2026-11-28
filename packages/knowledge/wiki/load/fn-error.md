<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-error"></a>

### `og.load.error`

Why a load failed.

```ts
og.load.error(world: World, asset: Asset): string | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that owns the asset. |
| `asset` | `Asset` | no | The handle. |

**Returns** `string | null`: The reason, naming the fix; null unless the load failed.

Binding symbol `og_load_error` · publish builds: kept

```rust
/// Why a load failed.
#[og::returns("The reason, naming the fix; null unless the load failed.")]
pub fn error(
    /// The world that owns the asset.
    world: World,
    /// The handle.
    asset: Asset,
) -> Option<String> {
}
```

<sub>Module `load` line 620</sub>
