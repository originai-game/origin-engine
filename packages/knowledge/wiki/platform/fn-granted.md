<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="fn-granted"></a>

### `og.platform.granted`

Whether this world granted purchase `purchase` (og.platform.grant). Inside a system, declare og.PlatformGrants among its reads.

```ts
og.platform.granted(world: World, purchase: string): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `purchase` | `string` | no | The purchase id. |

**Returns** `boolean`.

Binding symbol `og_platform_granted` · publish builds: kept

```rust
/// Whether this world granted purchase `purchase` (og.platform.grant). Inside a system, declare og.PlatformGrants among its reads.
pub fn granted(
    /// The world.
    world: World,
    /// The purchase id.
    purchase: String,
) -> bool {
}
```

<sub>Module `platform` line 513</sub>
