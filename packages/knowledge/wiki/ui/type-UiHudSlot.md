<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiHudSlot"></a>

### `UiHudSlot` (struct)

Resolved placement and presentation rules for one named HUD slot at the active breakpoint.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `zone` | `UiHudZone` | `"top-start"` | — | — | — | Semantic docking zone. |
| `order` | `number` | `0` | — | — | — | Ordering inside the docking zone (ascending). |
| `gap` | `number` | `0` | — | `cssPx` | — | Gap between items inside the slot, in CSS px. |
| `align` | `UiLayoutAlign` | `"start"` | — | — | — | Cross-axis alignment. |
| `direction` | `UiFlowDirection` | `"row"` | — | — | — | Stacking direction. |
| `compact` | `boolean` | `false` | — | — | — | Compact presentation requested for the active breakpoint. |
| `scale` | `number` | `0` | — | — | — | Uniform visual scale multiplier. |
| `opacity` | `number` | `0` | — | — | — | Opacity multiplier, 0 to 1. |
| `hidden` | `boolean` | `false` | — | — | — | Whether the slot is hidden at the active breakpoint. |

```rust
/// Resolved placement and presentation rules for one named HUD slot at the active breakpoint.
pub struct UiHudSlot {
    /// Semantic docking zone.
    pub zone: UiHudZone,
    /// Ordering inside the docking zone (ascending).
    pub order: i32,
    /// Gap between items inside the slot, in CSS px.
    #[og::unit(cssPx)]
    pub gap: f32,
    /// Cross-axis alignment.
    pub align: UiLayoutAlign,
    /// Stacking direction.
    pub direction: UiFlowDirection,
    /// Compact presentation requested for the active breakpoint.
    pub compact: bool,
    /// Uniform visual scale multiplier.
    pub scale: f32,
    /// Opacity multiplier, 0 to 1.
    pub opacity: f32,
    /// Whether the slot is hidden at the active breakpoint.
    pub hidden: bool,
}
```

<sub>Module `ui` line 257</sub>
