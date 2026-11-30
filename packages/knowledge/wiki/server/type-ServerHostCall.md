<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`server`](../server.md) · [index](../index.md)

<a id="type-ServerHostCall"></a>

### `ServerHostCall` (struct)

One queued server call carried by og_server_take as OGWire.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `request` | `number` | `0` | — | — | — | The call's request number. |
| `kind` | `ServerCallKind` | `"query"` | — | — | — | `query`, `mutation` or `action`. |
| `method` | `string` | `""` | — | — | — | The contract method name. |
| `args` | `WireValue` | `null` | — | — | — | The method arguments as a WireValue. |
| `idempotencyKey` | `string` | `""` | — | — | — | Deterministic idempotency key for safe mutation retries. |
| `tick` | `number` | `0` | — | — | — | The tick that made the request. |

```rust
/// One queued server call carried by og_server_take as OGWire.
pub struct ServerHostCall {
    /// The call's request number.
    pub request: u32,
    /// `query`, `mutation` or `action`.
    pub kind: ServerCallKind,
    /// The contract method name.
    pub method: String,
    /// The method arguments as a WireValue.
    pub args: WireValue,
    /// Deterministic idempotency key for safe mutation retries.
    pub idempotencyKey: String,
    /// The tick that made the request.
    pub tick: f64,
}
```

<sub>Module `server` line 40</sub>
