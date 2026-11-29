<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-LayersDump"></a>

### `LayersDump` (struct)

The UI layer stack alone (docs/ui.md §6).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | The tick. |
| `layers` | `WireValue` | `null` | — | — | — | The layer stack; empty without a UI module. |

```rust
/// The UI layer stack alone (docs/ui.md §6).
pub struct LayersDump {
    /// The tick.
    pub tick: u32,
    /// The layer stack; empty without a UI module.
    pub layers: WireValue,
}
```

<sub>Module `probe` line 980</sub>
