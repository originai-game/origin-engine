<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-MotionDump"></a>

### `MotionDump` (struct)

The UI motion alone (docs/ui.md §6): each element in a visual state or animating, with its states, what is moving, what plays and whether it is leaving.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | The tick. |
| `motion` | `WireValue` | `null` | — | — | — | The moving elements; empty without a UI module. |

```rust
/// The UI motion alone (docs/ui.md §6): each element in a visual state or animating, with its states, what is moving, what plays and whether it is leaving.
pub struct MotionDump {
    /// The tick.
    pub tick: u32,
    /// The moving elements; empty without a UI module.
    pub motion: WireValue,
}
```

<sub>Module `probe` line 988</sub>
