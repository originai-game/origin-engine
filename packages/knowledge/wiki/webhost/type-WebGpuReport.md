<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`webhost`](../webhost.md) · [index](../index.md)

<a id="type-WebGpuReport"></a>

### `WebGpuReport` (struct)

The renderer's WebGPU device, before the browser adds adapter identity.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `fallback` | `boolean` | `false` | — | — | — | Whether the adapter is software. |
| `limits` | `Readonly<Record<string, number>>` | `{}` | — | — | — | Device limits, keyed by their WebGPU names. |
| `features` | `readonly string[]` | `[]` | — | — | — | Enabled WebGPU feature names. |

```rust
/// The renderer's WebGPU device, before the browser adds adapter identity.
pub struct WebGpuReport {
    /// Whether the adapter is software.
    pub fallback: bool,
    /// Device limits, keyed by their WebGPU names.
    pub limits: Map<f64>,
    /// Enabled WebGPU feature names.
    pub features: List<String>,
}
```

<sub>Module `webhost` line 4</sub>
