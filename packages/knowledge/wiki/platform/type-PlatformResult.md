<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-PlatformResult"></a>

### `PlatformResult` (struct)

The answer to one call.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `request` | `number` | `0` | — | — | — | The call's request number. |
| `method` | `string` | `""` | — | — | — | Its method, such as `store.get`. |
| `ok` | `boolean` | `false` | — | — | — | Whether it succeeded. |
| `data` | `WireValue` | `null` | — | — | — | The answer (see each function); null on failure. |
| `error` | `PlatformError` | `{ code: "", message: "", retryable: false, revision: 0 }` | — | — | optional | Why it failed. |
| `tick` | `number` | `0` | — | — | — | The tick it was answered at. |
| `time` | `number` | `0` | — | `ms` | — | The host's clock when it answered, UTC milliseconds since 1970 (PlatformInfo.clock says whose); 0 when the host gave none. A slot call (saveSlot, loadSlot) answers the time of the store answer that ended it. |

```rust
/// The answer to one call.
pub struct PlatformResult {
    /// The call's request number.
    pub request: u32,
    /// Its method, such as `store.get`.
    pub method: String,
    /// Whether it succeeded.
    pub ok: bool,
    /// The answer (see each function); null on failure.
    pub data: WireValue,
    /// Why it failed.
    #[og::optional]
    pub error: PlatformError,
    /// The tick it was answered at.
    pub tick: u32,
    /// The host's clock when it answered, UTC milliseconds since 1970 (PlatformInfo.clock says whose); 0 when the host gave none. A slot call (saveSlot, loadSlot) answers the time of the store answer that ended it.
    #[og::unit(ms)]
    pub time: f64,
}
```

<sub>Module `platform` line 208</sub>
