<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiLayout"></a>

### `UiLayout` (struct)

Resolved declarative UI layout for the active viewport size class (engine defaults → active style pack's layout → configured layout).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `string` | `""` | — | — | — | Active layout asset ID, or empty for engine/pack defaults. |
| `density` | `UiDensity` | `"auto"` | — | — | — | Resolved control and spacing density. |
| `hud` | `UiHudLayout` | `{ maxAspect: 0, margin: 0, gap: 0, touchClearance: "stack", slots: {} }` | — | — | — | Resolved HUD topology and docking slots. |
| `screens` | `Readonly<Record<string, UiScreenRule>>` | `{}` | — | — | — | Resolved screen stage rules by screen role (`main-menu`, `pause`, `settings`, …). |

```rust
/// Resolved declarative UI layout for the active viewport size class (engine defaults → active style pack's layout → configured layout).
pub struct UiLayout {
    /// Active layout asset ID, or empty for engine/pack defaults.
    pub id: String,
    /// Resolved control and spacing density.
    pub density: UiDensity,
    /// Resolved HUD topology and docking slots.
    pub hud: UiHudLayout,
    /// Resolved screen stage rules by screen role (`main-menu`, `pause`, `settings`, …).
    pub screens: Map<UiScreenRule>,
}
```

<sub>Module `ui` line 314</sub>
