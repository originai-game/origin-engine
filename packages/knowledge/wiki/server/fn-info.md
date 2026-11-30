<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`server`](../server.md) · [index](../index.md)

<a id="fn-info"></a>

### `og.server.info`

Status of the game server connection and pending calls.

```ts
og.server.info(world: World): ServerInfo
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `ServerInfo`.

Binding symbol `og_server_info` · publish builds: kept

```rust
/// Status of the game server connection and pending calls.
pub fn info(
    /// The world.
    world: World,
) -> ServerInfo {
}
```

<sub>Module `server` line 220</sub>
