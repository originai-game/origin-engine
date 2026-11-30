<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiScreenRule"></a>

### `UiScreenRule` (struct)

Resolved ScreenStage layout rule for one screen role at the active breakpoint.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `arrangement` | `UiScreenArrangement` | `"rail-start"` | — | — | — | Spatial arrangement. |
| `measure` | `UiLayoutMeasure` | `"xs"` | — | — | — | Width cap for the primary content column. |
| `padding` | `number` | `0` | — | `cssPx` | — | Stage outer padding, in CSS px. |
| `gap` | `number` | `0` | — | `cssPx` | — | Gap between stage sections, in CSS px. |
| `showAside` | `boolean` | `false` | — | — | — | Whether the secondary aside rail is shown at the active breakpoint. |
| `showFooter` | `boolean` | `false` | — | — | — | Whether the in-flow footer bar is shown at the active breakpoint. |

```rust
/// Resolved ScreenStage layout rule for one screen role at the active breakpoint.
pub struct UiScreenRule {
    /// Spatial arrangement.
    pub arrangement: UiScreenArrangement,
    /// Width cap for the primary content column.
    pub measure: UiLayoutMeasure,
    /// Stage outer padding, in CSS px.
    #[og::unit(cssPx)]
    pub padding: f32,
    /// Gap between stage sections, in CSS px.
    #[og::unit(cssPx)]
    pub gap: f32,
    /// Whether the secondary aside rail is shown at the active breakpoint.
    pub showAside: bool,
    /// Whether the in-flow footer bar is shown at the active breakpoint.
    pub showFooter: bool,
}
```

<sub>Module `ui` line 296</sub>
