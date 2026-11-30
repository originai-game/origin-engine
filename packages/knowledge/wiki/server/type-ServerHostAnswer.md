<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`server`](../server.md) · [index](../index.md)

<a id="type-ServerHostAnswer"></a>

### `ServerHostAnswer` (struct)

A server host's answer carried by og_server_answer as OGWire.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ok` | `boolean` | `false` | — | — | optional | Whether the call succeeded; an absent discriminator is refused. |
| `data` | `WireValue` | `null` | — | — | — | The method result on success. |
| `error` | `ServerHostError` | `{ code: "failed", message: "" }` | — | — | optional | The error on failure. |
| `time` | `number` | `0` | — | — | optional | The server's UTC clock in milliseconds, when known. |

```rust
/// A server host's answer carried by og_server_answer as OGWire.
pub struct ServerHostAnswer {
    /// Whether the call succeeded; an absent discriminator is refused.
    #[og::optional]
    pub ok: bool,
    /// The method result on success.
    pub data: WireValue,
    /// The error on failure.
    #[og::optional]
    pub error: ServerHostError,
    /// The server's UTC clock in milliseconds, when known.
    #[og::optional]
    pub time: f64,
}
```

<sub>Module `server` line 68</sub>
