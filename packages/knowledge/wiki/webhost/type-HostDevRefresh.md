<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`webhost`](../webhost.md) · [index](../index.md)

<a id="type-HostDevRefresh"></a>

### `HostDevRefresh` (struct)

A live edit's measured work; failures use Result's reason.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ms` | `number` | `0` | — | — | — | Total elapsed milliseconds. |
| `steps` | `Readonly<Record<string, number>>` | `{}` | — | — | — | Elapsed milliseconds by named step. |
| `warnings` | `readonly string[]` | `[]` | — | — | — | Warnings raised by the edit. |

```rust
/// A live edit's measured work; failures use Result's reason.
pub struct HostDevRefresh {
    /// Total elapsed milliseconds.
    pub ms: f64,
    /// Elapsed milliseconds by named step.
    pub steps: Map<f64>,
    /// Warnings raised by the edit.
    pub warnings: List<String>,
}
```

<sub>Module `webhost` line 14</sub>
