<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`webhost`](../webhost.md) · [index](../index.md)

<a id="type-WebPanicReport"></a>

### `WebPanicReport` (struct)

The first Rust panic recorded before a wasm trap.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `string` | `""` | — | — | — | Always panic. |
| `message` | `string` | `""` | — | — | — | The panic's message. |
| `location` | `string` | `""` | — | — | — | File, line and column, or empty if unknown. |
| `tick` | `number` | `0` | — | — | — | The world's tick when the panic happened. |
| `lane` | `string \| null` | `null` | — | — | — | Lane site, or null on the engine thread. |

```rust
/// The first Rust panic recorded before a wasm trap.
pub struct WebPanicReport {
    /// Always panic.
    pub kind: String,
    /// The panic's message.
    pub message: String,
    /// File, line and column, or empty if unknown.
    pub location: String,
    /// The world's tick when the panic happened.
    pub tick: f64,
    /// Lane site, or null on the engine thread.
    pub lane: Option<String>,
}
```

<sub>Module `webhost` line 76</sub>
