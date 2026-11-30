<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="file-layout"></a>
### `file:layout`

Checked `file.layout` author declaration.

Checked `file["layout"](input)` declaration from `@origingame/engine/author`.

```ts
/** Checked `file.layout` author declaration. */
export type Input = ({
/** Ignored author annotation. */
readonly "about"?: unknown;
/** Target spacing and hit-target density. */
readonly "density"?: (((InputDefinitions["LayoutDensity"])) | ((null)));
/** Parent layout (`@layouts/<slug>` or a `ref(...)` to a `file.layout`). */
readonly "extends"?: (((InputDefinitions["LayoutBase"])) | ((null)));
/** HUD band, safe margins, touch clearance, and named docking slots. */
readonly "hud"?: (((InputDefinitions["HudLayoutSpec"])) | ((null)));
/** Per-screen stage rules keyed by kebab-case screen name (`main-menu`, `pause`, …). */
readonly "screens"?: (Readonly<Record<string, (InputDefinitions["ScreenRuleSpec"])>>);
/** Slot class overrides (`Screen.*`, `Hud.*`, or any `Component.slot[.variant]`). */
readonly "variants"?: (Readonly<Record<string, (string)>>);
});
export interface InputDefinitions {
/** Per-breakpoint refinement table shared by HUD slots and screen rules. */
readonly "BreakpointOverrides": ({
readonly "desktop"?: (((InputDefinitions["HudSlotPatch"])) | ((null)));
readonly "phoneLandscape"?: (((InputDefinitions["HudSlotPatch"])) | ((null)));
readonly "phonePortrait"?: (((InputDefinitions["HudSlotPatch"])) | ((null)));
readonly "tablet"?: (((InputDefinitions["HudSlotPatch"])) | ((null)));
readonly "ultrawide"?: (((InputDefinitions["HudSlotPatch"])) | ((null)));
});
/** Per-breakpoint refinement table shared by HUD slots and screen rules. */
readonly "BreakpointOverrides2": ({
readonly "desktop"?: (((InputDefinitions["ScreenRulePatch"])) | ((null)));
readonly "phoneLandscape"?: (((InputDefinitions["ScreenRulePatch"])) | ((null)));
readonly "phonePortrait"?: (((InputDefinitions["ScreenRulePatch"])) | ((null)));
readonly "tablet"?: (((InputDefinitions["ScreenRulePatch"])) | ((null)));
readonly "ultrawide"?: (((InputDefinitions["ScreenRulePatch"])) | ((null)));
});
/** A content identity, never a runtime handle or an instruction to evaluate
another entry. The project graph validates names, existence, subresources,
module access and target kinds. A field declares its allowed kinds with
`x-og-ref-kinds` schema metadata, not a second kind inside this token.
`x-og-ref-factories` instead requires an original declaration (no suffix),
for source consumers such as parameterized model programs or theme recipes. */
readonly "ContentRef": ({
readonly "$ogRef": (string);
});
/** Authored HUD topology configuration. */
readonly "HudLayoutSpec": ({
/** Default gap between items inside HUD docking zones in CSS px. */
readonly "gap"?: ((number) | (null));
/** Outer safe margin inside the HUD band in CSS px. */
readonly "margin"?: ((number) | (null));
/** Maximum HUD aspect ratio on ultrawide displays (`0` disables capping;
unset uses the engine default 16:9). */
readonly "maxAspect"?: ((number) | (null));
/** Named HUD docking slots (`vitals`, `minimap`, `abilities`, `ammo`, …). */
readonly "slots"?: (Readonly<Record<string, (InputDefinitions["HudSlotSpec"])>>);
/** How bottom HUD zones clear touch controls on coarse pointers. */
readonly "touchClearance"?: (((InputDefinitions["HudTouchClearance"])) | ((null)));
});
/** Sparse patch for one HUD slot (used both inline and inside breakpoint overrides). */
readonly "HudSlotPatch": ({
readonly "align"?: (((InputDefinitions["LayoutAlign"])) | ((null)));
readonly "compact"?: ((boolean) | (null));
readonly "direction"?: (((InputDefinitions["LayoutFlowDirection"])) | ((null)));
readonly "gap"?: ((number) | (null));
readonly "hidden"?: ((boolean) | (null));
readonly "opacity"?: ((number) | (null));
readonly "order"?: ((number) | (null));
readonly "scale"?: ((number) | (null));
readonly "zone"?: (((InputDefinitions["HudZone"])) | ((null)));
});
/** Authored HUD slot rule with optional per-breakpoint overrides. */
readonly "HudSlotSpec": ({
readonly "align"?: (((InputDefinitions["LayoutAlign"])) | ((null)));
readonly "compact"?: ((boolean) | (null));
readonly "direction"?: (((InputDefinitions["LayoutFlowDirection"])) | ((null)));
readonly "gap"?: ((number) | (null));
readonly "hidden"?: ((boolean) | (null));
readonly "opacity"?: ((number) | (null));
readonly "order"?: ((number) | (null));
readonly "overrides"?: (((InputDefinitions["BreakpointOverrides"])) | ((null)));
readonly "scale"?: ((number) | (null));
readonly "zone"?: (((InputDefinitions["HudZone"])) | ((null)));
});
/** How corner and bottom HUD slots clear on-screen touch controls when a touch
surface is active. */
readonly "HudTouchClearance": ((("stack") & (string)) | (("inset") & (string)) | (("overlay") & (string)));
/** Semantic docking region inside a `<HudStage>` or anchor for a HUD region. */
readonly "HudZone": ("top-start" | "top-center" | "top-end" | "center-start" | "center" | "center-end" | "bottom-start" | "bottom-center" | "bottom-end" | "floating") & (string);
/** Cross-axis alignment inside a HUD zone or screen region. */
readonly "LayoutAlign": ("start" | "center" | "end" | "stretch") & (string);
/** Parent layout extended by a `file.layout` declaration. */
readonly "LayoutBase": (((string)) | ((InputDefinitions["ContentRef"])));
/** Target control and spacing density emitted as `density-<name>` data on the
UI root (`Auto` leaves density to viewport/pointer variants). */
readonly "LayoutDensity": ("auto" | "compact" | "comfortable" | "touch" | "pad") & (string);
/** Main-axis stacking direction for items inside a HUD slot or zone. */
readonly "LayoutFlowDirection": ("row" | "column") & (string);
/** Width cap for `<ScreenStage>`'s primary column. */
readonly "LayoutMeasure": ("xs" | "sm" | "md" | "lg" | "xl" | "full") & (string);
/** Spatial arrangement of a `<ScreenStage>`. */
readonly "ScreenArrangement": ((("rail-start") & (string)) | (("rail-end") & (string)) | (("center") & (string)) | (("split") & (string)) | (("bottom-stack") & (string)) | (("sheet") & (string)));
/** Sparse patch for one screen stage rule. */
readonly "ScreenRulePatch": ({
readonly "arrangement"?: (((InputDefinitions["ScreenArrangement"])) | ((null)));
readonly "gap"?: ((number) | (null));
readonly "measure"?: (((InputDefinitions["LayoutMeasure"])) | ((null)));
readonly "padding"?: ((number) | (null));
readonly "showAside"?: ((boolean) | (null));
readonly "showFooter"?: ((boolean) | (null));
});
/** Authored `<ScreenStage>` rule with optional per-breakpoint overrides. */
readonly "ScreenRuleSpec": ({
readonly "arrangement"?: (((InputDefinitions["ScreenArrangement"])) | ((null)));
readonly "gap"?: ((number) | (null));
readonly "measure"?: (((InputDefinitions["LayoutMeasure"])) | ((null)));
readonly "overrides"?: (((InputDefinitions["BreakpointOverrides2"])) | ((null)));
readonly "padding"?: ((number) | (null));
readonly "showAside"?: ((boolean) | (null));
readonly "showFooter"?: ((boolean) | (null));
});
}
```
