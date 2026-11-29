<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-SharedHostConnect"></a>

### `SharedHostConnect` (struct)

Ask the shared-world session provider for a connection.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `world` | `string` | `""` | — | — | — | World id. |
| `reconnect` | `boolean` | `false` | — | — | — | Reconnecting after a lost connection. |

```rust
/// Ask the shared-world session provider for a connection.
pub struct SharedHostConnect {
    /// World id.
    pub world: String,
    /// Reconnecting after a lost connection.
    pub reconnect: bool,
}
```

<sub>Module `hosttransport` line 154</sub>
