<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeUiFrame"></a>

### `NativeUiFrame` (struct)

The native checker's current reading. Paint observations not yet supplied by

the renderer are empty lists, never guessed measurements.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `viewport` | `NativeUiViewport` | `{ width: 0, height: 0, dpr: 0, safeArea: [], coarsePointer: false, highContrast: false, reducedMotion: false, covered: [], breakpoint: "" }` | — | — | — | Surface and host accessibility preferences. |
| `style` | `string` | `""` | — | — | — | Configured style name; empty for the default style. |
| `contrast` | `Contrast` | `"standard"` | — | — | — | Contrast variant in effect. |
| `sounds` | `Readonly<Record<string, boolean>>` | `{}` | — | — | — | Whether each named style event has a sound. |
| `primary` | `readonly (readonly number[])[]` | `[]` | — | — | — | Primary, hovered and active palette colors in linear RGBA. |
| `elements` | `readonly NativeUiElement[]` | `[]` | — | — | — | Laid-out UI elements. |
| `overlaps` | `readonly NativeUiOverlap[]` | `[]` | — | — | — | Observed element overlaps. |
| `stats` | `NativeUiStats` | `{ elements: 0, rebuilt: 0, laidOut: 0, keptCommands: 0 }` | — | — | — | Layout and retained-command counts. |
| `draws` | `number` | `0` | — | — | — | Draw calls reported for the frame. |
| `texts` | `readonly NativeUiText[]` | `[]` | — | — | — | Drawn text lines. |
| `fills` | `readonly NativeUiFill[]` | `[]` | — | — | — | Drawn solid and image fills. |
| `a11y` | `NativeUiA11y` | `{ focused: "", focusOrder: [], nodes: [] }` | — | — | — | Accessibility focus and node reading. |
| `motion` | `readonly NativeUiMotion[]` | `[]` | — | — | — | Elements with declared visual states. |
| `warnings` | `readonly string[]` | `[]` | — | — | — | Diagnostics associated with this reading. |

```rust
/// The native checker's current reading. Paint observations not yet supplied by
/// the renderer are empty lists, never guessed measurements.
pub struct NativeUiFrame {
    /// Surface and host accessibility preferences.
    pub viewport: NativeUiViewport,
    /// Configured style name; empty for the default style.
    pub style: String,
    /// Contrast variant in effect.
    pub contrast: Contrast,
    /// Whether each named style event has a sound.
    pub sounds: Map<bool>,
    /// Primary, hovered and active palette colors in linear RGBA.
    pub primary: List<List<f32>>,
    /// Laid-out UI elements.
    pub elements: List<NativeUiElement>,
    /// Observed element overlaps.
    pub overlaps: List<NativeUiOverlap>,
    /// Layout and retained-command counts.
    pub stats: NativeUiStats,
    /// Draw calls reported for the frame.
    pub draws: u32,
    /// Drawn text lines.
    pub texts: List<NativeUiText>,
    /// Drawn solid and image fills.
    pub fills: List<NativeUiFill>,
    /// Accessibility focus and node reading.
    pub a11y: NativeUiA11y,
    /// Elements with declared visual states.
    pub motion: List<NativeUiMotion>,
    /// Diagnostics associated with this reading.
    pub warnings: List<String>,
}
```

<sub>Module `nativehost` line 236</sub>
