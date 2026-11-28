<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="type-SharedStatus"></a>

### `SharedStatus` (struct)

The session, as a HUD or the probe reads it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `state` | `string` | `""` | — | — | — | `off`, `connecting`, `joined`, `reconnecting` or `refused`. |
| `host` | `string` | `""` | — | — | — | What carries the session here: the session provider's name (`static` for a fixed endpoint, `player` for the platform's), or `none`. |
| `transport` | `string` | `""` | — | — | — | The connection's transport: `ws` (WebSocket) or `wt` (WebTransport, snapshots as datagrams); empty without one. |
| `world` | `string` | `""` | — | — | — | The world joined. |
| `player` | `string` | `""` | — | — | — | This player's opaque id; empty before the welcome. |
| `name` | `string` | `""` | — | — | — | This player's display name. |
| `inSight` | `number` | `0` | — | — | — | The remote avatars held. |
| `others` | `number` | `0` | — | — | — | Visitors near this one the server does not send (past its 64 nearest). |
| `serverTick` | `number` | `0` | — | `ticks` | — | The newest server tick received. |
| `serverHz` | `number` | `0` | — | — | — | The server's tick rate. |
| `proposals` | `number` | `0` | — | — | — | Proposals sent. |
| `corrections` | `number` | `0` | — | — | — | Corrections received (og.SharedCorrected). |
| `bytesIn` | `number` | `0` | — | `bytes` | — | Bytes received in this session. |
| `bytesOut` | `number` | `0` | — | `bytes` | — | Bytes sent in this session. |
| `reason` | `string` | `""` | — | — | — | Why the last session ended or was refused; empty while none did. |

```rust
/// The session, as a HUD or the probe reads it.
pub struct SharedStatus {
    /// `off`, `connecting`, `joined`, `reconnecting` or `refused`.
    pub state: String,
    /// What carries the session here: the session provider's name (`static` for a fixed endpoint, `player` for the platform's), or `none`.
    pub host: String,
    /// The connection's transport: `ws` (WebSocket) or `wt` (WebTransport, snapshots as datagrams); empty without one.
    pub transport: String,
    /// The world joined.
    pub world: String,
    /// This player's opaque id; empty before the welcome.
    pub player: String,
    /// This player's display name.
    pub name: String,
    /// The remote avatars held.
    pub inSight: u32,
    /// Visitors near this one the server does not send (past its 64 nearest).
    pub others: u32,
    /// The newest server tick received.
    #[og::unit(ticks)]
    pub serverTick: f64,
    /// The server's tick rate.
    pub serverHz: u32,
    /// Proposals sent.
    pub proposals: f64,
    /// Corrections received (og.SharedCorrected).
    pub corrections: u32,
    /// Bytes received in this session.
    #[og::unit(bytes)]
    pub bytesIn: f64,
    /// Bytes sent in this session.
    #[og::unit(bytes)]
    pub bytesOut: f64,
    /// Why the last session ended or was refused; empty while none did.
    pub reason: String,
}
```

<sub>Module `shared` line 225</sub>
