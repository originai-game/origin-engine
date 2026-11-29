<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-WfcOverlapResult"></a>

### `WfcOverlapResult` (struct)

What og.procgen.wfcOverlap made.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `values` | `Uint32Array` | — | — | — | — | width × height values, row-major from the top. |
| `patterns` | `number` | `0` | — | — | — | Distinct patterns found in the sample. |
| `attempt` | `number` | `0` | — | — | — | The most tries a solve took, from 1. |

```rust
/// What og.procgen.wfcOverlap made.
pub struct WfcOverlapResult {
    /// width × height values, row-major from the top.
    pub values: Uint32Array,
    /// Distinct patterns found in the sample.
    pub patterns: u32,
    /// The most tries a solve took, from 1.
    pub attempt: u32,
}
```

<sub>Module `procgen` line 807</sub>
