<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`server`](../server.md) · [index](../index.md)

<a id="type-ServerNoticeData"></a>

### `ServerNoticeData` (struct)

A notice announced by og.ServerNotice.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `notice` | `number` | `0` | — | — | — | Its sequence number. |
| `name` | `string` | `""` | — | — | — | The contract notice name. |
| `data` | `WireValue` | `null` | — | — | — | The notice payload. |
| `tick` | `number` | `0` | — | — | — | The tick it was applied at. |
| `timeMs` | `number` | `0` | — | `ms` | — | The server's UTC clock in milliseconds, or 0. |

```rust
/// A notice announced by og.ServerNotice.
pub struct ServerNoticeData {
    /// Its sequence number.
    pub notice: u32,
    /// The contract notice name.
    pub name: String,
    /// The notice payload.
    pub data: WireValue,
    /// The tick it was applied at.
    pub tick: u32,
    /// The server's UTC clock in milliseconds, or 0.
    #[og::unit(ms)]
    pub timeMs: f64,
}
```

<sub>Module `server` line 132</sub>
