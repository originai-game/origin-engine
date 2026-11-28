<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-Viewport"></a>

### `Viewport` (struct)

The play surface the UI lays out in, in CSS px and device pixels per CSS px.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `1280` | — | `cssPx` | — | Its width; omitted is 1280. |
| `height` | `number` | `720` | — | `cssPx` | — | Its height; omitted is 720. |
| `dpr` | `number` | `1` | — | — | — | Device pixels per CSS pixel; rectangles snap to device pixels. |
| `safeArea` | `Insets` | `{ left: 0, top: 0, right: 0, bottom: 0 }` | — | — | — | The device's unsafe margins (notch, home indicator); the root pads by them, and CSS env(safe-area-inset-*) reads them with the covered region folded in (covered). |
| `smallWidth` | `number` | `0` | — | `cssPx` | optional | The surface's width with the browser's own controls (address bar, toolbars) shown, as CSS's small viewport: what svw, svi and svmin read; vw and dvw read width. Omitted or 0 is width (native hosts have no such controls). |
| `smallHeight` | `number` | `0` | — | `cssPx` | optional | Its height with the browser's controls shown (CSS svh); omitted or 0 is height. |
| `largeWidth` | `number` | `0` | — | `cssPx` | optional | Its width with the browser's controls hidden (CSS lvw); omitted or 0 is width. |
| `largeHeight` | `number` | `0` | — | `cssPx` | optional | Its height with the browser's controls hidden (CSS lvh); omitted or 0 is height. |
| `coarsePointer` | `boolean` | `false` | — | — | — | A touch screen or another coarse pointer. |
| `reducedMotion` | `boolean` | `false` | — | — | optional | The page prefers reduced motion (prefers-reduced-motion: reduce, from the web shell): the UI's theme only fades, whatever UiDesc.reducedMotion says. Omitted is false. |
| `highContrast` | `boolean` | `false` | — | — | optional | The page prefers more contrast (prefers-contrast: more, from the web shell): the UI's theme is the high-contrast one, whatever UiDesc.contrast says. Omitted is false. |
| `covered` | `UiRect` | `{ x: 0, y: 0, width: 0, height: 0 }` | — | — | optional | Where the host's own control covers the surface: on a published page the web shell's round Back to the Portal, top left (about 12, 12 to 52, 52 CSS px). It is folded into the safe-area inset that costs the least surface. Empty (omitted) is none: native hosts and pages without Back. |
| `breakpoint` | `Breakpoint` | `"desktop"` | — | — | — | Its size class: phone portrait or landscape, tablet, desktop. |
| `hud` | `UiRect` | `{ x: 0, y: 0, width: 0, height: 0 }` | — | — | optional | The HUD band (read only): the safe area, where toasts lay out and a HUD document's CSS env(-og-hud-inset-*) places it; a game drawing its own HUD reads it so it sits with them on an ultrawide. Ignored where a host passes a viewport in. |

```rust
/// The play surface the UI lays out in, in CSS px and device pixels per CSS px.
pub struct Viewport {
    /// Its width; omitted is 1280.
    #[og::default(1280)]
    #[og::unit(cssPx)]
    pub width: f32,
    /// Its height; omitted is 720.
    #[og::default(720)]
    #[og::unit(cssPx)]
    pub height: f32,
    /// Device pixels per CSS pixel; rectangles snap to device pixels.
    #[og::default(1)]
    pub dpr: f32,
    /// The device's unsafe margins (notch, home indicator); the root pads by them, and CSS env(safe-area-inset-*) reads them with the covered region folded in (covered).
    pub safeArea: Insets,
    /// The surface's width with the browser's own controls (address bar, toolbars) shown, as CSS's small viewport: what svw, svi and svmin read; vw and dvw read width. Omitted or 0 is width (native hosts have no such controls).
    #[og::unit(cssPx)]
    #[og::optional]
    pub smallWidth: f32,
    /// Its height with the browser's controls shown (CSS svh); omitted or 0 is height.
    #[og::unit(cssPx)]
    #[og::optional]
    pub smallHeight: f32,
    /// Its width with the browser's controls hidden (CSS lvw); omitted or 0 is width.
    #[og::unit(cssPx)]
    #[og::optional]
    pub largeWidth: f32,
    /// Its height with the browser's controls hidden (CSS lvh); omitted or 0 is height.
    #[og::unit(cssPx)]
    #[og::optional]
    pub largeHeight: f32,
    /// A touch screen or another coarse pointer.
    pub coarsePointer: bool,
    /// The page prefers reduced motion (prefers-reduced-motion: reduce, from the web shell): the UI's theme only fades, whatever UiDesc.reducedMotion says. Omitted is false.
    #[og::optional]
    pub reducedMotion: bool,
    /// The page prefers more contrast (prefers-contrast: more, from the web shell): the UI's theme is the high-contrast one, whatever UiDesc.contrast says. Omitted is false.
    #[og::optional]
    pub highContrast: bool,
    /// Where the host's own control covers the surface: on a published page the web shell's round Back to the Portal, top left (about 12, 12 to 52, 52 CSS px). It is folded into the safe-area inset that costs the least surface. Empty (omitted) is none: native hosts and pages without Back.
    #[og::optional]
    pub covered: UiRect,
    /// Its size class: phone portrait or landscape, tablet, desktop.
    pub breakpoint: Breakpoint,
    /// The HUD band (read only): the safe area, where toasts lay out and a HUD document's CSS env(-og-hud-inset-*) places it; a game drawing its own HUD reads it so it sits with them on an ultrawide. Ignored where a host passes a viewport in.
    #[og::optional]
    pub hud: UiRect,
}
```

<sub>Module `ui` line 39</sub>
