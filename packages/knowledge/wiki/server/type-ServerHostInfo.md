<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`server`](../server.md) · [index](../index.md)

<a id="type-ServerHostInfo"></a>

### `ServerHostInfo` (struct)

Host attachment carried by og_server_set_host as OGWire.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `host` | `string` | `"none"` | — | — | — | The server transport name (`http`, `memory`, or `none`). |
| `connected` | `boolean` | `false` | — | — | — | Whether the server transport is currently connected. |
| `player` | `string` | `""` | — | — | — | Authenticated opaque player id assigned by the server, or empty. |
| `name` | `string` | `""` | — | — | — | Display name assigned by the server, or empty. |

```rust
/// Host attachment carried by og_server_set_host as OGWire.
pub struct ServerHostInfo {
    /// The server transport name (`http`, `memory`, or `none`).
    #[og::default("none")]
    pub host: String,
    /// Whether the server transport is currently connected.
    pub connected: bool,
    /// Authenticated opaque player id assigned by the server, or empty.
    pub player: String,
    /// Display name assigned by the server, or empty.
    pub name: String,
}
```

<sub>Module `server` line 27</sub>
