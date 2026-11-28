<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-WfcResult"></a>

### `WfcResult` (struct)

What og.procgen.wfc made, row-major from the top, returned as native TypedArrays over binary wire.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tiles` | `Uint32Array` | — | — | — | — | Each cell's tile index. |
| `rotations` | `Uint8Array` | — | — | — | — | Each cell's quarter turns clockwise (0 to 3). |
| `attempt` | `number` | `0` | — | — | — | The try that succeeded, from 1. |

```rust
/// What og.procgen.wfc made, row-major from the top, returned as native TypedArrays over binary wire.
pub struct WfcResult {
    /// Each cell's tile index.
    pub tiles: Uint32Array,
    /// Each cell's quarter turns clockwise (0 to 3).
    pub rotations: Uint8Array,
    /// The try that succeeded, from 1.
    pub attempt: u32,
}
```

<sub>Module `procgen` line 362</sub>
