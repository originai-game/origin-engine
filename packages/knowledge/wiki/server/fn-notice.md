<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`server`](../server.md) · [index](../index.md)

<a id="fn-notice"></a>

### `og.server.notice`

Read a server notice announced by og.ServerNotice. The engine keeps the last 256.

```ts
og.server.notice(world: World, notice: number): ServerNoticeData | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `notice` | `number` | no | og.ServerNotice.notice. |

**Returns** `ServerNoticeData | null`: Null for an unknown or evicted notice, or inside a lockstep system that writes shared state.

Binding symbol `og_server_notice` · publish builds: kept

```rust
/// Read a server notice announced by og.ServerNotice. The engine keeps the last 256.
#[og::returns("Null for an unknown or evicted notice, or inside a lockstep system that writes shared state.")]
pub fn notice(
    /// The world.
    world: World,
    /// og.ServerNotice.notice.
    notice: u32,
) -> Option<ServerNoticeData> {
}
```

<sub>Module `server` line 210</sub>
