<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-RoomMessageData"></a>

### `RoomMessageData` (struct)

A message another peer sent: what og.RoomMessage announced.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `message` | `number` | `0` | — | — | — | Its number (og.RoomMessage.message): 1 for the first message this engine received, counting up. |
| `from` | `number` | `0` | — | — | — | The sender's peer number. |
| `tick` | `number` | `0` | — | — | — | The tick it was delivered at. |
| `data` | `WireValue` | `null` | — | — | — | What it carries, when it was sent as a JSON value; null when it was sent as bytes. |
| `bytes` | `Uint8Array \| null` | `null` | — | — | — | What it carries, when it was sent as bytes. |

```rust
/// A message another peer sent: what og.RoomMessage announced.
pub struct RoomMessageData {
    /// Its number (og.RoomMessage.message): 1 for the first message this engine received, counting up.
    pub message: u32,
    /// The sender's peer number.
    pub from: u32,
    /// The tick it was delivered at.
    pub tick: u32,
    /// What it carries, when it was sent as a JSON value; null when it was sent as bytes.
    pub data: WireValue,
    /// What it carries, when it was sent as bytes.
    pub bytes: Option<Uint8Array>,
}
```

<sub>Module `platform` line 842</sub>
