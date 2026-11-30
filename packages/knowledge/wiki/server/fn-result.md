<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`server`](../server.md) · [index](../index.md)

<a id="fn-result"></a>

### `og.server.result`

Read the answer to a server call once it has arrived at a tick boundary.

```ts
og.server.result(world: World, request: number): ServerResult | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `request` | `number` | no | The request number returned by query, mutate or action. |

**Returns** `ServerResult | null`: Null while in flight, for an unknown request, or inside a lockstep system that writes shared state.

Binding symbol `og_server_result` · publish builds: kept

```rust
/// Read the answer to a server call once it has arrived at a tick boundary.
#[og::returns("Null while in flight, for an unknown request, or inside a lockstep system that writes shared state.")]
pub fn result(
    /// The world.
    world: World,
    /// The request number returned by query, mutate or action.
    request: u32,
) -> Option<ServerResult> {
}
```

<sub>Module `server` line 200</sub>
