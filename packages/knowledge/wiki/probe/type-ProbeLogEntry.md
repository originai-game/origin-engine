<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ProbeLogEntry"></a>

### `ProbeLogEntry` (struct)

One probe log or warning entry.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | The tick when it was recorded. |
| `warning` | `boolean` | `false` | — | — | — | True for a warning or refusal reason. |
| `text` | `string` | `""` | — | — | — | The message. |

```rust
/// One probe log or warning entry.
pub struct ProbeLogEntry {
    /// The tick when it was recorded.
    pub tick: u32,
    /// True for a warning or refusal reason.
    pub warning: bool,
    /// The message.
    pub text: String,
}
```

<sub>Module `probe` line 1230</sub>
