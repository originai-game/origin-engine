<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`server`](../server.md) · [index](../index.md)

<a id="type-ServerHostNotice"></a>

### `ServerHostNotice` (struct)

A server-pushed notice carried by og_server_notify as OGWire.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | The contract notice name. |
| `data` | `WireValue` | `null` | — | — | — | The notice payload. |
| `time` | `number` | `0` | — | — | optional | The server's UTC clock in milliseconds, when known. |

```rust
/// A server-pushed notice carried by og_server_notify as OGWire.
pub struct ServerHostNotice {
    /// The contract notice name.
    pub name: String,
    /// The notice payload.
    pub data: WireValue,
    /// The server's UTC clock in milliseconds, when known.
    #[og::optional]
    pub time: f64,
}
```

<sub>Module `server` line 83</sub>
