<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-UiDump"></a>

### `UiDump` (struct)

The UI tree, flattened in draw order.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | The tick. |
| `surface` | `UiSurface \| null` | `null` | — | — | — | The surface the bounds are on; null without a UI module. |
| `style` | `WireValue` | `null` | — | — | optional | Active UI style pack and theme summary; null without a UI module. |
| `elements` | `readonly UiElement[]` | `[]` | — | — | — | The elements. |

```rust
/// The UI tree, flattened in draw order.
pub struct UiDump {
    /// The tick.
    pub tick: u32,
    /// The surface the bounds are on; null without a UI module.
    pub surface: Option<UiSurface>,
    /// Active UI style pack and theme summary; null without a UI module.
    #[og::optional]
    pub style: WireValue,
    /// The elements.
    pub elements: List<UiElement>,
}
```

<sub>Module `probe` line 953</sub>
