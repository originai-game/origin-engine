<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="record-SharedJoined"></a>

### `og.SharedJoined` (event)

The server took this client in: sent at the start of the tick after its welcome arrived, and again after a reconnect.

Token `og.SharedJoined`, registered under the schema name `og.SharedJoined`; its value type is `SharedJoined`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `player` | `string` | `""` | — | — | — | This player's opaque id, the provider's (at most 63 bytes). |
| `name` | `string` | `""` | — | — | — | This player's display name (at most 63 bytes). |
| `resumed` | `boolean` | `false` | — | — | — | Whether the server resumed this avatar from before a lost connection (it stayed where it was for the others). |

```rust
/// The server took this client in: sent at the start of the tick after its welcome arrived, and again after a reconnect.
#[og::event]
pub struct SharedJoined {
    /// This player's opaque id, the provider's (at most 63 bytes).
    pub player: String,
    /// This player's display name (at most 63 bytes).
    pub name: String,
    /// Whether the server resumed this avatar from before a lost connection (it stayed where it was for the others).
    pub resumed: bool,
}
```

<sub>Module `shared` line 95</sub>
