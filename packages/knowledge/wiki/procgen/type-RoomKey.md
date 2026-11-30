<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-RoomKey"></a>

### `RoomKey` (struct)

Where a key lies.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `key` | `number` | `0` | — | — | — | The key's number (an edge's lock). |
| `room` | `number` | `0` | — | — | — | The room holding it. |

```rust
/// Where a key lies.
pub struct RoomKey {
    /// The key's number (an edge's lock).
    pub key: u32,
    /// The room holding it.
    pub room: u32,
}
```

<sub>Module `procgen` line 721</sub>
