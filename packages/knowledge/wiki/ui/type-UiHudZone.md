<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiHudZone"></a>

### `UiHudZone` (enum)

Semantic docking region inside a HudStage or anchor for a HudRegion.

A string: one of the variants below. The zero value is `"top-start"`.

| Variant | Doc |
|---|---|
| `"top-start"` | Top-leading corner of the HUD band. |
| `"top-center"` | Top-centre edge of the HUD band. |
| `"top-end"` | Top-trailing corner of the HUD band. |
| `"center-start"` | Middle-leading edge of the HUD band. |
| `"center"` | Centre of the HUD band (interaction prompts, crosshairs). |
| `"center-end"` | Middle-trailing edge of the HUD band. |
| `"bottom-start"` | Bottom-leading corner of the HUD band. |
| `"bottom-center"` | Bottom-centre edge of the HUD band. |
| `"bottom-end"` | Bottom-trailing corner of the HUD band. |
| `"floating"` | Free-floating layer inside the HUD band. |

```rust
/// Semantic docking region inside a HudStage or anchor for a HudRegion.
pub enum UiHudZone {
    /// Top-leading corner of the HUD band.
    #[og::name("top-start")]
    topStart,
    /// Top-centre edge of the HUD band.
    #[og::name("top-center")]
    topCenter,
    /// Top-trailing corner of the HUD band.
    #[og::name("top-end")]
    topEnd,
    /// Middle-leading edge of the HUD band.
    #[og::name("center-start")]
    centerStart,
    /// Centre of the HUD band (interaction prompts, crosshairs).
    center,
    /// Middle-trailing edge of the HUD band.
    #[og::name("center-end")]
    centerEnd,
    /// Bottom-leading corner of the HUD band.
    #[og::name("bottom-start")]
    bottomStart,
    /// Bottom-centre edge of the HUD band.
    #[og::name("bottom-center")]
    bottomCenter,
    /// Bottom-trailing corner of the HUD band.
    #[og::name("bottom-end")]
    bottomEnd,
    /// Free-floating layer inside the HUD band.
    floating,
}
```

<sub>Module `ui` line 160</sub>
