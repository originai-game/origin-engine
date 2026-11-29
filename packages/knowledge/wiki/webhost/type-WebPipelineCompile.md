<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`webhost`](../webhost.md) · [index](../index.md)

<a id="type-WebPipelineCompile"></a>

### `WebPipelineCompile` (struct)

One asynchronous pipeline request and its completion, if settled.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `label` | `string` | `""` | — | — | — | Pipeline label. |
| `asked` | `number` | `0` | — | — | — | Request time in milliseconds. |
| `made` | `number \| null` | `null` | — | — | — | Completion time in milliseconds, or null while compiling. |
| `how` | `string \| null` | `null` | — | — | — | Completion path, or null while compiling. |

```rust
/// One asynchronous pipeline request and its completion, if settled.
pub struct WebPipelineCompile {
    /// Pipeline label.
    pub label: String,
    /// Request time in milliseconds.
    pub asked: f64,
    /// Completion time in milliseconds, or null while compiling.
    pub made: Option<f64>,
    /// Completion path, or null while compiling.
    pub how: Option<String>,
}
```

<sub>Module `webhost` line 38</sub>
