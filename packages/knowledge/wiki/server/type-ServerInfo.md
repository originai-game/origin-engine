<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`server`](../server.md) · [index](../index.md)

<a id="type-ServerInfo"></a>

### `ServerInfo` (struct)

Status of the attached game server host.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `host` | `string` | `""` | — | — | — | The host name (`http`, `memory`, or `none`). |
| `connected` | `boolean` | `false` | — | — | — | Whether the server host is connected. |
| `pending` | `number` | `0` | — | — | — | Number of in-flight calls awaiting answers. |
| `player` | `string` | `""` | — | — | — | Authenticated opaque player id, or empty. |
| `name` | `string` | `""` | — | — | — | Player display name, or empty. |

```rust
/// Status of the attached game server host.
pub struct ServerInfo {
    /// The host name (`http`, `memory`, or `none`).
    pub host: String,
    /// Whether the server host is connected.
    pub connected: bool,
    /// Number of in-flight calls awaiting answers.
    pub pending: u32,
    /// Authenticated opaque player id, or empty.
    pub player: String,
    /// Player display name, or empty.
    pub name: String,
}
```

<sub>Module `server` line 147</sub>
