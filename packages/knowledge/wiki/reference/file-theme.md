<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="file-theme"></a>
### `file:theme`

A recipe selects dimensions and overlays a complete structured pack patch. Dimension names are data read by the domain, not a schema-maintained list.

Checked `file["theme"](input)` declaration from `@origingame/engine/author`.

```ts
/** A recipe selects dimensions and overlays a complete structured pack patch.
Dimension names are data read by the domain, not a schema-maintained list. */
export type Input = ({
readonly "about"?: ((string) | (null));
readonly "color"?: (((InputDefinitions["ThemeColor"])) | ((null)));
readonly "density"?: ((string) | (null));
readonly "effects"?: ((string) | (null));
readonly "extends"?: (((InputDefinitions["ThemeBase"])) | ((null)));
/** How the controls stand on the pack's drawn parts (`lipped`, `flat`). */
readonly "frame"?: ((string) | (null));
/** The display lettering of headings and the wordmark (`drop`, `outline`, `glow`, `slant`). */
readonly "heading"?: ((string) | (null));
readonly "icons"?: ((string) | (null));
/** The spatial layout defaults (`rail`, `centered`, `arcade`, `compact`). */
readonly "layout"?: ((string) | (null));
readonly "material"?: ((string) | (null));
readonly "motion"?: ((string) | (null));
readonly "ornament"?: (((InputDefinitions["OrnamentInput"])) | ((null)));
readonly "pack"?: (((InputDefinitions["PackInput"])) | ((null)));
/** Values for the holes (`{panel-pad}`) the picked dimensions' slot
classes leave, over the dimensions' own defaults. */
readonly "params"?: ((Readonly<Record<string, (string)>>) | (null));
/** The stage's ground behind the screens (`stripes`, `sunburst`, `grid`…). */
readonly "pattern"?: ((string) | (null));
/** How the current choice is shown (`sticker`, `ribbon`, `cursor`, `underline`). */
readonly "selection"?: ((string) | (null));
readonly "shape"?: ((string) | (null));
readonly "sound"?: ((string) | (null));
readonly "type"?: ((string) | (null));
/** Built-in mix-in names, applied in order after the parent recipe. */
readonly "with"?: ((ReadonlyArray<(string)> | (number extends ((string)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
});
export interface InputDefinitions {
/** A shared value or an explicit complete light/dark pair. */
readonly "Adaptive": (((InputDefinitions["Schemes"])) | ((string)));
/** A shared value or an explicit complete light/dark pair. */
readonly "Adaptive10": (((InputDefinitions["Schemes10"])) | ((ReadonlyArray<(number)> & { readonly length: 4 })));
/** A shared value or an explicit complete light/dark pair. */
readonly "Adaptive11": ((((InputDefinitions["Schemes11"])) & { readonly "brief"?: never; readonly "fill"?: never; readonly "repeat"?: never; readonly "size"?: never; readonly "slice"?: never; readonly "src"?: never; readonly "tint"?: never; readonly "width"?: never; }) | (((InputDefinitions["NineSlice"])) & { readonly "dark"?: never; readonly "light"?: never; }));
/** A shared value or an explicit complete light/dark pair. */
readonly "Adaptive12": ((((InputDefinitions["Schemes12"])) & { readonly "$ogRef"?: never; }) | (((InputDefinitions["ContentRef"])) & { readonly "dark"?: never; readonly "light"?: never; }));
/** A shared value or an explicit complete light/dark pair. */
readonly "Adaptive13": (((InputDefinitions["Schemes13"])) | ((InputDefinitions["Insets"])));
/** A shared value or an explicit complete light/dark pair. */
readonly "Adaptive14": (((InputDefinitions["Schemes14"])) | ((boolean)));
/** A shared value or an explicit complete light/dark pair. */
readonly "Adaptive15": (((InputDefinitions["Schemes15"])) | ((InputDefinitions["Repeat"])));
/** A shared value or an explicit complete light/dark pair. */
readonly "Adaptive2": (((InputDefinitions["Schemes2"])) | ((Readonly<Record<string, (InputDefinitions["Adaptive3"])>>)));
/** A shared value or an explicit complete light/dark pair. */
readonly "Adaptive3": (((InputDefinitions["Schemes3"])) | ((InputDefinitions["Palette"])));
/** A shared value or an explicit complete light/dark pair. */
readonly "Adaptive4": (((InputDefinitions["Schemes4"])) | ((number)));
/** A shared value or an explicit complete light/dark pair. */
readonly "Adaptive5": (((InputDefinitions["Schemes5"])) | ((Readonly<Record<string, (InputDefinitions["Adaptive4"])>>)));
/** A shared value or an explicit complete light/dark pair. */
readonly "Adaptive6": (((InputDefinitions["Schemes6"])) | ((Readonly<Record<string, (InputDefinitions["Adaptive7"])>>)));
/** A shared value or an explicit complete light/dark pair. */
readonly "Adaptive7": (((InputDefinitions["Schemes7"])) | ((InputDefinitions["FontSize"])));
/** A shared value or an explicit complete light/dark pair. */
readonly "Adaptive8": (((InputDefinitions["Schemes8"])) | ((Readonly<Record<string, (InputDefinitions["Adaptive"])>>)));
/** A shared value or an explicit complete light/dark pair. */
readonly "Adaptive9": (((InputDefinitions["Schemes9"])) | ((Readonly<Record<string, (InputDefinitions["Adaptive10"])>>)));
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
/** The same interaction event vocabulary for global and slot-local values. */
readonly "Events": ({
readonly "back"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "cancel"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "close"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "confirm"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "countdown"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "error"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "hover"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "levelup"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "notify"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "open"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "press"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "purchase"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "reward"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "select"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "step"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "swipe"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "tab"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "tick"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "toggle"?: (((InputDefinitions["Sound"])) | ((null)));
readonly "unlock"?: (((InputDefinitions["Sound"])) | ((null)));
});
/** The same interaction event vocabulary for global and slot-local values. */
readonly "Events2": ({
readonly "back"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "cancel"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "close"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "confirm"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "countdown"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "error"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "hover"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "levelup"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "notify"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "open"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "press"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "purchase"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "reward"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "select"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "step"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "swipe"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "tab"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "tick"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "toggle"?: (((InputDefinitions["Haptic"])) | ((null)));
readonly "unlock"?: (((InputDefinitions["Haptic"])) | ((null)));
});
readonly "FontSize": (((number)) | ((ReadonlyArray<(number)> & { readonly length: 2 })));
readonly "Haptic": ("tick" | "tap" | "thud" | "double" | "buzz" | "success" | "warning" | "error" | "none") & (string);
readonly "HapticBinding": (((InputDefinitions["Haptic"])) | ((InputDefinitions["Events2"])));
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
readonly "Insets": (((InputDefinitions["Nonnegative"])) | ((ReadonlyArray<(InputDefinitions["Nonnegative"])> & { readonly length: 4 })));
/** Cross-axis alignment inside a HUD zone or screen region. */
readonly "LayoutAlign": ("start" | "center" | "end" | "stretch") & (string);
/** Target control and spacing density emitted as `density-<name>` data on the
UI root (`Auto` leaves density to viewport/pointer variants). */
readonly "LayoutDensity": ("auto" | "compact" | "comfortable" | "touch" | "pad") & (string);
/** Main-axis stacking direction for items inside a HUD slot or zone. */
readonly "LayoutFlowDirection": ("row" | "column") & (string);
/** Width cap for `<ScreenStage>`'s primary column. */
readonly "LayoutMeasure": ("xs" | "sm" | "md" | "lg" | "xl" | "full") & (string);
/** Inline layout patch carried inside a `file.pack` or theme `layout` dimension
(no `extends` or `about`). */
readonly "LayoutPatchInput": ({
readonly "density"?: (((InputDefinitions["LayoutDensity"])) | ((null)));
readonly "hud"?: (((InputDefinitions["HudLayoutSpec"])) | ((null)));
readonly "screens"?: (Readonly<Record<string, (InputDefinitions["ScreenRuleSpec"])>>);
readonly "variants"?: (Readonly<Record<string, (string)>>);
});
readonly "NineSlice": ({
/** The art-brief kind a replacement is drawn to (`styleFrame`,
`styleButton`, `ornament`), as the shell's key art and logo name
theirs. */
readonly "brief"?: (((InputDefinitions["PartBrief"])) | ((null)));
/** Unset paints the centre. */
readonly "fill"?: (((InputDefinitions["Adaptive14"])) | ((null)));
readonly "repeat"?: (((InputDefinitions["Adaptive15"])) | ((null)));
/** The image's size in pixels, `[width, height]`, that `slice` is
measured in: an image put in its place (a generated one of the same
name) is drawn at this size, so the slice stays (`og style validate`
checks it). */
readonly "size"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
readonly "slice": (InputDefinitions["Adaptive13"]);
readonly "src": (InputDefinitions["Adaptive12"]);
readonly "tint"?: (((InputDefinitions["Adaptive14"])) | ((null)));
/** Unset draws at the slice's own widths, in points. */
readonly "width"?: (((InputDefinitions["Adaptive13"])) | ((null)));
});
readonly "Nonnegative": (number);
readonly "OrnamentInput": (((string)) | ((InputDefinitions["OrnamentSlots"])));
/** Per-piece names from the ornament dimension, not arbitrary object keys. */
readonly "OrnamentSlots": ({
readonly "button"?: ((string) | (null));
readonly "chip"?: ((string) | (null));
readonly "panel"?: ((string) | (null));
readonly "plate"?: ((string) | (null));
readonly "slot"?: ((string) | (null));
});
/** One style layer. Class resolution, CSS parsing, scheme-pair semantics,
slot names and referenced content are checked by the pack domain validator. */
readonly "PackInput": ({
/** Ignored author annotation, deliberately arbitrary JSON data. */
readonly "about"?: unknown;
readonly "contrast"?: (((InputDefinitions["Theme"])) | ((null)));
/** Target control and spacing density (`auto`, `compact`, `comfortable`, `touch`, `pad`). */
readonly "density"?: (((InputDefinitions["LayoutDensity"])) | ((null)));
/** Named UI particle resources; seed, delay and restart belong to the node. */
readonly "emitters"?: (Readonly<Record<string, (InputDefinitions["Adaptive12"])>>);
/** Ordered font faces; family, weight and style belong to each face. */
readonly "fonts"?: (ReadonlyArray<(InputDefinitions["ContentRef"])> | (number extends ((InputDefinitions["ContentRef"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "haptics"?: (Readonly<Record<string, (InputDefinitions["HapticBinding"])>>);
readonly "iconSet"?: (((InputDefinitions["ContentRef"])) | ((null)));
readonly "icons"?: (Readonly<Record<string, (InputDefinitions["ContentRef"])>>);
/** Named nine-slice art; names are kebab-case. */
readonly "images"?: (Readonly<Record<string, (InputDefinitions["Adaptive11"])>>);
/** Optional inline spatial layout patch (screen rules, HUD slots, and layout variant classes). */
readonly "layout"?: (((InputDefinitions["LayoutPatchInput"])) | ((null)));
/** Named subtree shaders; parameters belong to each checked material. */
readonly "materials"?: (Readonly<Record<string, (InputDefinitions["Adaptive12"])>>);
readonly "scheme"?: (((InputDefinitions["Scheme"])) | ((null)));
readonly "seeds"?: (((InputDefinitions["Seeds"])) | ((null)));
/** An event maps to a sound; a Component.slot[.variant] maps to events. */
readonly "sounds"?: (Readonly<Record<string, (InputDefinitions["SoundBinding"])>>);
readonly "theme"?: (((InputDefinitions["Theme"])) | ((null)));
/** Component.slot[.variant] -> class string; empty declares the slot. */
readonly "variants"?: (Readonly<Record<string, (string)>>);
});
readonly "Palette": (((string)) | ((Readonly<Record<string, (InputDefinitions["Adaptive"])>>)));
/** The art-brief kinds a pack's drawn part is (packages/knowledge's
`UI_KINDS`). */
readonly "PartBrief": ("styleFrame" | "styleButton" | "ornament") & (string);
readonly "Range": (((number)) | ((ReadonlyArray<(number)> & { readonly length: 2 })));
readonly "Repeat": ("stretch" | "tile") & (string);
readonly "Scheme": ("light" | "dark") & (string);
readonly "Schemes": ({
readonly "dark": (string);
readonly "light": (string);
});
readonly "Schemes10": ({
readonly "dark": (ReadonlyArray<(number)> & { readonly length: 4 });
readonly "light": (ReadonlyArray<(number)> & { readonly length: 4 });
});
readonly "Schemes11": ({
readonly "dark": (InputDefinitions["NineSlice"]);
readonly "light": (InputDefinitions["NineSlice"]);
});
readonly "Schemes12": ({
readonly "dark": (InputDefinitions["ContentRef"]);
readonly "light": (InputDefinitions["ContentRef"]);
});
readonly "Schemes13": ({
readonly "dark": (InputDefinitions["Insets"]);
readonly "light": (InputDefinitions["Insets"]);
});
readonly "Schemes14": ({
readonly "dark": (boolean);
readonly "light": (boolean);
});
readonly "Schemes15": ({
readonly "dark": (InputDefinitions["Repeat"]);
readonly "light": (InputDefinitions["Repeat"]);
});
readonly "Schemes2": ({
readonly "dark": (Readonly<Record<string, (InputDefinitions["Adaptive3"])>>);
readonly "light": (Readonly<Record<string, (InputDefinitions["Adaptive3"])>>);
});
readonly "Schemes3": ({
readonly "dark": (InputDefinitions["Palette"]);
readonly "light": (InputDefinitions["Palette"]);
});
readonly "Schemes4": ({
readonly "dark": (number);
readonly "light": (number);
});
readonly "Schemes5": ({
readonly "dark": (Readonly<Record<string, (InputDefinitions["Adaptive4"])>>);
readonly "light": (Readonly<Record<string, (InputDefinitions["Adaptive4"])>>);
});
readonly "Schemes6": ({
readonly "dark": (Readonly<Record<string, (InputDefinitions["Adaptive7"])>>);
readonly "light": (Readonly<Record<string, (InputDefinitions["Adaptive7"])>>);
});
readonly "Schemes7": ({
readonly "dark": (InputDefinitions["FontSize"]);
readonly "light": (InputDefinitions["FontSize"]);
});
readonly "Schemes8": ({
readonly "dark": (Readonly<Record<string, (InputDefinitions["Adaptive"])>>);
readonly "light": (Readonly<Record<string, (InputDefinitions["Adaptive"])>>);
});
readonly "Schemes9": ({
readonly "dark": (Readonly<Record<string, (InputDefinitions["Adaptive10"])>>);
readonly "light": (Readonly<Record<string, (InputDefinitions["Adaptive10"])>>);
});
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
readonly "Seeds": ({
readonly "accent"?: (((InputDefinitions["Adaptive"])) | ((null)));
readonly "danger"?: (((InputDefinitions["Adaptive"])) | ((null)));
readonly "hud"?: (((InputDefinitions["Adaptive"])) | ((null)));
readonly "info"?: (((InputDefinitions["Adaptive"])) | ((null)));
readonly "neutral"?: (((InputDefinitions["Adaptive"])) | ((null)));
readonly "primary"?: (((InputDefinitions["Adaptive"])) | ((null)));
readonly "success"?: (((InputDefinitions["Adaptive"])) | ((null)));
readonly "team"?: (((InputDefinitions["Adaptive"])) | ((null)));
readonly "warn"?: (((InputDefinitions["Adaptive"])) | ((null)));
});
readonly "Sound": ({
/** Empty clips silence an underlying layer only when volume is zero. */
readonly "clips"?: (ReadonlyArray<(InputDefinitions["ContentRef"])> | (number extends ((InputDefinitions["ContentRef"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Playback rate or [low, high]; unset is 1. */
readonly "pitch"?: (((InputDefinitions["Range"])) | ((null)));
/** Gain or [low, high]; unset is 1. */
readonly "volume"?: (((InputDefinitions["Range"])) | ((null)));
});
readonly "SoundBinding": ((((InputDefinitions["Sound"])) & { readonly "back"?: never; readonly "cancel"?: never; readonly "close"?: never; readonly "confirm"?: never; readonly "countdown"?: never; readonly "error"?: never; readonly "hover"?: never; readonly "levelup"?: never; readonly "notify"?: never; readonly "open"?: never; readonly "press"?: never; readonly "purchase"?: never; readonly "reward"?: never; readonly "select"?: never; readonly "step"?: never; readonly "swipe"?: never; readonly "tab"?: never; readonly "tick"?: never; readonly "toggle"?: never; readonly "unlock"?: never; }) | (((InputDefinitions["Events"])) & { readonly "clips"?: never; readonly "pitch"?: never; readonly "volume"?: never; }));
/** NSH Tailwind theme sections, as consumed by Theme::from_json after scheme
splitting. Numerical scales are numbers, not arbitrary CSS/JSON values. */
readonly "Theme": ({
readonly "aspect"?: (((InputDefinitions["Adaptive5"])) | ((null)));
readonly "blur"?: (((InputDefinitions["Adaptive5"])) | ((null)));
readonly "breakpoints"?: (((InputDefinitions["Adaptive5"])) | ((null)));
readonly "colors"?: (((InputDefinitions["Adaptive2"])) | ((null)));
readonly "container"?: (((InputDefinitions["Adaptive5"])) | ((null)));
readonly "dropShadow"?: (((InputDefinitions["Adaptive8"])) | ((null)));
readonly "duration"?: (((InputDefinitions["Adaptive5"])) | ((null)));
/** Cubic Bezier control points [x1, y1, x2, y2]. */
readonly "ease"?: (((InputDefinitions["Adaptive9"])) | ((null)));
readonly "fontFamily"?: (((InputDefinitions["Adaptive8"])) | ((null)));
readonly "fontSize"?: (((InputDefinitions["Adaptive6"])) | ((null)));
readonly "fontWeight"?: (((InputDefinitions["Adaptive5"])) | ((null)));
readonly "insetShadow"?: (((InputDefinitions["Adaptive8"])) | ((null)));
readonly "leading"?: (((InputDefinitions["Adaptive5"])) | ((null)));
readonly "opacity"?: (((InputDefinitions["Adaptive5"])) | ((null)));
readonly "perspective"?: (((InputDefinitions["Adaptive5"])) | ((null)));
readonly "radius"?: (((InputDefinitions["Adaptive5"])) | ((null)));
/** Root em in points. */
readonly "rem"?: (((InputDefinitions["Adaptive4"])) | ((null)));
readonly "scale"?: (((InputDefinitions["Adaptive5"])) | ((null)));
/** CSS box-shadow values. */
readonly "shadow"?: (((InputDefinitions["Adaptive8"])) | ((null)));
/** Base spacing unit in points. */
readonly "spacing"?: (((InputDefinitions["Adaptive4"])) | ((null)));
readonly "stroke"?: (((InputDefinitions["Adaptive5"])) | ((null)));
/** CSS text-shadow values. */
readonly "textShadow"?: (((InputDefinitions["Adaptive8"])) | ((null)));
readonly "tracking"?: (((InputDefinitions["Adaptive5"])) | ((null)));
});
readonly "ThemeBase": (((string)) | ((InputDefinitions["ContentRef"])));
readonly "ThemeColor": ({
/** Any independent literal CSS colour. */
readonly "accent"?: ((string) | (null));
/** Any independent literal CSS colour. */
readonly "danger"?: ((string) | (null));
/** Any independent literal CSS colour. */
readonly "neutral"?: ((string) | (null));
readonly "scheme"?: (((InputDefinitions["ThemeScheme"])) | ((null)));
/** Any independent literal CSS colour; domain parsing rejects variables. */
readonly "source"?: ((string) | (null));
readonly "variant"?: ((string) | (null));
});
readonly "ThemeScheme": ("light" | "dark") & (string);
}
```
