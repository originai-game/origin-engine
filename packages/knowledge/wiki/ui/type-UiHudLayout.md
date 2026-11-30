<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiHudLayout"></a>

### `UiHudLayout` (struct)

Resolved HUD band topology at the active breakpoint.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `maxAspect` | `number` | `0` | — | — | — | Maximum HUD aspect ratio on ultrawide screens; 0 disables capping. |
| `margin` | `number` | `0` | — | `cssPx` | — | Outer safe margin inside the HUD band, in CSS px. |
| `gap` | `number` | `0` | — | `cssPx` | — | Default gap between HUD items, in CSS px. |
| `touchClearance` | `UiTouchClearance` | `"stack"` | — | — | — | How bottom HUD slots clear on-screen touch controls. |
| `slots` | `Readonly<Record<string, UiHudSlot>>` | `{}` | — | — | — | Resolved named HUD slots (`vitals`, `minimap`, `abilities`, `ammo`, …). |

```rust
/// Resolved HUD band topology at the active breakpoint.
pub struct UiHudLayout {
    /// Maximum HUD aspect ratio on ultrawide screens; 0 disables capping.
    pub maxAspect: f32,
    /// Outer safe margin inside the HUD band, in CSS px.
    #[og::unit(cssPx)]
    pub margin: f32,
    /// Default gap between HUD items, in CSS px.
    #[og::unit(cssPx)]
    pub gap: f32,
    /// How bottom HUD slots clear on-screen touch controls.
    pub touchClearance: UiTouchClearance,
    /// Resolved named HUD slots (`vitals`, `minimap`, `abilities`, `ammo`, …).
    pub slots: Map<UiHudSlot>,
}
```

<sub>Module `ui` line 280</sub>
