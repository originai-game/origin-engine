<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-MouseInfo"></a>

### `MouseInfo` (struct)

The mouse as the host reads it (og.input.mouse).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `raw` | `boolean` | `false` | — | — | — | Raw input is asked for (MouseDesc.raw). |
| `rawActive` | `boolean` | `false` | — | — | — | The lock now delivers raw movement: the browser granted unadjustedMovement. False while unlocked. |
| `rawUnsupported` | `boolean` | `false` | — | — | — | The browser refused unadjustedMovement (Firefox, Safari, Linux): its lock moves with the OS's acceleration. |

```rust
/// The mouse as the host reads it (og.input.mouse).
pub struct MouseInfo {
    /// Raw input is asked for (MouseDesc.raw).
    pub raw: bool,
    /// The lock now delivers raw movement: the browser granted unadjustedMovement. False while unlocked.
    pub rawActive: bool,
    /// The browser refused unadjustedMovement (Firefox, Safari, Linux): its lock moves with the OS's acceleration.
    pub rawUnsupported: bool,
}
```

<sub>Module `input` line 342</sub>
