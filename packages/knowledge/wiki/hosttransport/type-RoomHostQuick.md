<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-RoomHostQuick"></a>

### `RoomHostQuick` (struct)

A matchmaking request.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `mode` | `string` | `""` | — | — | — | Matchmaking pool. |
| `players` | `number` | `0` | — | — | — | Number of peers to match. |
| `timeoutMs` | `number` | `0` | — | — | — | Timeout in milliseconds; zero waits indefinitely. |
| `name` | `string` | `""` | — | — | — | Player name. |

```rust
/// A matchmaking request.
pub struct RoomHostQuick {
    /// Matchmaking pool.
    pub mode: String,
    /// Number of peers to match.
    pub players: u32,
    /// Timeout in milliseconds; zero waits indefinitely.
    pub timeoutMs: u32,
    /// Player name.
    pub name: String,
}
```

<sub>Module `hosttransport` line 28</sub>
