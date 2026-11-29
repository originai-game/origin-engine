<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-SweepFrame"></a>

### `SweepFrame` (struct)

One frame of a sweep.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `value` | `WireValue` | `null` | — | — | — | The value patched in. |
| `tick` | `number` | `0` | — | — | — | The tick captured. |
| `png` | `string` | `""` | — | — | — | The PNG, base64. |

```rust
/// One frame of a sweep.
pub struct SweepFrame {
    /// The value patched in.
    pub value: WireValue,
    /// The tick captured.
    pub tick: u32,
    /// The PNG, base64.
    pub png: String,
}
```

<sub>Module `probe` line 675</sub>
