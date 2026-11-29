<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ProbeGetResult"></a>

### `ProbeGetResult` (struct)

Outcome of a synchronous probe get call.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ok` | `boolean` | `false` | — | — | — | True when the target was read. |
| `value` | `WireValue` | `null` | — | — | optional | The read value, when ok is true. |
| `error` | `string` | `""` | — | — | optional | Why the read was refused, when ok is false. |

```rust
/// Outcome of a synchronous probe get call.
pub struct ProbeGetResult {
    /// True when the target was read.
    pub ok: bool,
    /// The read value, when ok is true.
    #[og::optional]
    pub value: WireValue,
    /// Why the read was refused, when ok is false.
    #[og::optional]
    pub error: String,
}
```

<sub>Module `probe` line 1257</sub>
