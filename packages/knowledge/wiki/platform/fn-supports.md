<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-supports"></a>

### `og.platform.supports`

Whether the host answers platform method `method` (`purchase.buy`, `ad.show`, `share`: og.platform.info's capabilities): what to offer the player before asking. A method it lacks is answered `unavailable`.

```ts
og.platform.supports(world: World, method: string): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `method` | `string` | no | The method. |

**Returns** `boolean`.

Binding symbol `og_platform_supports` · publish builds: kept

```rust
/// Whether the host answers platform method `method` (`purchase.buy`, `ad.show`, `share`: og.platform.info's capabilities): what to offer the player before asking. A method it lacks is answered `unavailable`.
pub fn supports(
    /// The world.
    world: World,
    /// The method.
    method: String,
) -> bool {
}
```

<sub>Module `platform` line 715</sub>
