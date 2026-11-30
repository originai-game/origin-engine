<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`server`](../server.md) · [index](../index.md)

<a id="type-ServerResult"></a>

### `ServerResult` (struct)

The answer to one server call.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `request` | `number` | `0` | — | — | — | The call's request number. |
| `method` | `string` | `""` | — | — | — | The contract method name. |
| `kind` | `string` | `""` | — | — | — | `query`, `mutation` or `action`. |
| `ok` | `boolean` | `false` | — | — | — | Whether the call succeeded. |
| `data` | `WireValue` | `null` | — | — | — | The returned data on success; null on failure. |
| `error` | `ServerError` | `{ code: "", message: "", retryable: false }` | — | — | optional | Why it failed. |
| `tick` | `number` | `0` | — | — | — | The tick the answer was applied at. |
| `timeMs` | `number` | `0` | — | `ms` | — | The server's UTC clock in milliseconds when it answered, or 0. |

```rust
/// The answer to one server call.
pub struct ServerResult {
    /// The call's request number.
    pub request: u32,
    /// The contract method name.
    pub method: String,
    /// `query`, `mutation` or `action`.
    pub kind: String,
    /// Whether the call succeeded.
    pub ok: bool,
    /// The returned data on success; null on failure.
    pub data: WireValue,
    /// Why it failed.
    #[og::optional]
    pub error: ServerError,
    /// The tick the answer was applied at.
    pub tick: u32,
    /// The server's UTC clock in milliseconds when it answered, or 0.
    #[og::unit(ms)]
    pub timeMs: f64,
}
```

<sub>Module `server` line 110</sub>
