<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ProbeSetResult"></a>

### `ProbeSetResult` (struct)

Outcome of a synchronous probe set call.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ok` | `boolean` | `false` | — | — | — | True when the field was written. |
| `error` | `string` | `""` | — | — | optional | Why the write was refused, when ok is false. |

```rust
/// Outcome of a synchronous probe set call.
pub struct ProbeSetResult {
    /// True when the field was written.
    pub ok: bool,
    /// Why the write was refused, when ok is false.
    #[og::optional]
    pub error: String,
}
```

<sub>Module `probe` line 1248</sub>
