<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `ui` module

The engine's UI: TSX components (@origingame/engine/ui's mount) styled by Tailwind classes and the style pack, laid out and drawn over the frame, and answered to the probe (dump_ui, touch_move_to). These calls configure it and read it back.

Lengths are CSS pixels of the play surface (origin top left, y down), the unit of og.Input and the probe. Input is decided against the previous tick's boxes, so a scripted touch_move_to and a click agree.

- **TypeScript**: functions are the namespace `og.ui`; components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Index**: [every module](index.md).

```rust
//! The engine's UI: TSX components (@origingame/engine/ui's mount) styled by Tailwind classes and the style pack, laid out and drawn over the frame, and answered to the probe (dump_ui, touch_move_to). These calls configure it and read it back.
//! Lengths are CSS pixels of the play surface (origin top left, y down), the unit of og.Input and the probe. Input is decided against the previous tick's boxes, so a scripted touch_move_to and a click agree.
#![og::module(ui)]
  // declarations follow, each on its own page
```

<sub>Module `ui` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`TextAlign`](ui/type-TextAlign.md) | enum |  | How the lines of a label align. |
| [`Scheme`](ui/type-Scheme.md) | enum |  | The palette: games run on a stage, so dark is the default. |
| [`Insets`](ui/type-Insets.md) | struct |  | Padding or margins on four sides. |
| [`Viewport`](ui/type-Viewport.md) | struct |  | The play surface the UI lays out in, in CSS px and device pixels per CSS px. |
| [`UiDesc`](ui/type-UiDesc.md) | desc struct |  | How the UI looks: the scheme, its fonts, the contrast, the seed colours its palette is derived from, motion, transparency, the icon atlas, the style and the sounds. |
| [`UiDensity`](ui/type-UiDensity.md) | enum |  | Target control and spacing density resolved from the active UI layout and style pack. |
| [`UiHudZone`](ui/type-UiHudZone.md) | enum |  | Semantic docking region inside a HudStage or anchor for a HudRegion. |
| [`UiTouchClearance`](ui/type-UiTouchClearance.md) | enum |  | How bottom HUD slots clear on-screen touch controls on coarse-pointer surfaces. |
| [`UiLayoutAlign`](ui/type-UiLayoutAlign.md) | enum |  | Cross-axis alignment inside a HUD zone or screen region. |
| [`UiFlowDirection`](ui/type-UiFlowDirection.md) | enum |  | Stacking direction inside a HUD slot or zone. |
| [`UiScreenArrangement`](ui/type-UiScreenArrangement.md) | enum |  | Spatial arrangement of a ScreenStage. |
| [`UiLayoutMeasure`](ui/type-UiLayoutMeasure.md) | enum |  | Primary column width cap for a ScreenStage. |
| [`UiHudSlot`](ui/type-UiHudSlot.md) | struct |  | Resolved placement and presentation rules for one named HUD slot at the active breakpoint. |
| [`UiHudLayout`](ui/type-UiHudLayout.md) | struct |  | Resolved HUD band topology at the active breakpoint. |
| [`UiScreenRule`](ui/type-UiScreenRule.md) | struct |  | Resolved ScreenStage layout rule for one screen role at the active breakpoint. |
| [`UiLayout`](ui/type-UiLayout.md) | struct |  | Resolved declarative UI layout for the active viewport size class (engine defaults → active style pack's layout → configured layout). |
| [`UiSeeds`](ui/type-UiSeeds.md) | desc struct |  | The colours a UI palette is derived from (packages/design/tokens/seed.css): every ground, ink, accent, state, status and team colour follows them, each scheme keeping its text and team inks at 4.5:1,… |
| [`UiSounds`](ui/type-UiSounds.md) | desc struct |  | Sounds the UI plays through og-audio (the ui bus) on its events; null is silent. |
| [`UiTheme`](ui/type-UiTheme.md) | struct |  | What the UI draws with, read-only: the style pack's theme (the default pack with the game's over it) in the scheme and contrast in effect, in the design tokens' own names, and the player's settings i… |
| [`og.ui.configure`](ui/fn-configure.md) | function | `(world: World, desc?: UiDesc): Result<void>` | Set how the UI looks (the scheme, fonts, style, sounds, motion…), typically in GameDesc.start; it takes effect from the next tick. |
| [`og.ui.viewport`](ui/fn-viewport.md) | function | `(world: World): Viewport` | This tick's play surface as the UI lays out on it: the render target's size, safe area and covered region in CSS px and device pixels per CSS px, from what the host reports. |
| [`og.ui.theme`](ui/fn-theme.md) | function | `(world: World): UiTheme` | The style values the UI draws with. |
| [`og.ui.layout`](ui/fn-layout.md) | function | `(world: World): UiLayout` | The resolved UI layout (screen arrangements, HUD docking slots, touch clearance, density) for this tick's viewport. |
| [`TextSpan`](ui/type-TextSpan.md) | struct |  | A named attribute range in plain text for presentation stores and rich text. |
| [`Breakpoint`](ui/type-Breakpoint.md) | enum |  | The play surface's size class. |
| [`ColorVision`](ui/type-ColorVision.md) | enum |  | A colour vision deficiency filter (UiDesc.colorVision). |
| [`ColorVisionFilter`](ui/type-ColorVisionFilter.md) | enum |  | What UiDesc.colorVision does to the frame. |
| [`Contrast`](ui/type-Contrast.md) | enum |  | The theme variant: high contrast remaps muted inks, fills and lines to the style's stronger ones and outlines every control (no new colour). |
| [`UiRect`](ui/type-UiRect.md) | struct |  | A rectangle of the play surface. |
| [`IconAtlasDesc`](ui/type-IconAtlasDesc.md) | desc struct |  | The icon atlas: a texture of equal cells in a grid, named in reading order, or an icon set cooked like a font (font). |
| [`UiInlineImage`](ui/type-UiInlineImage.md) | desc struct |  | A picture rich text draws inline by name ([img=<name>]). |
| [`UiPointer`](ui/type-UiPointer.md) | struct |  | The primary pointer as the UI reads it this tick. |
| [`og.ui.framePointer`](ui/fn-framePointer.md) | function | `(): UiPointer` | The primary pointer of the frame being built, without the world: for a component that hit-tests a shape it draws itself (a pie's wedges, a wheel's slices) by angle and radius rather than by rectangle… |
| [`og.ui.frameCursor`](ui/fn-frameCursor.md) | function | `(): Cursor` | The pointer's shape the last frame resolved (never auto): the `cursor-*` class of the TSX element the pointer is over, or of its nearest ancestor that names one, else default; none while the virtual … |
| [`og.ui.frameViewport`](ui/fn-frameViewport.md) | function | `(): Viewport` | The play surface of the frame being built: og.ui.viewport without the world, for code that only builds UI. |
| [`og.ui.nodeRect`](ui/fn-nodeRect.md) | function | `(world: World, node: number): UiRect \| null` | A retained TSX node's last painted box, in the UI units of UiEvent pointer coordinates. |
| [`og.ui.hasIcon`](ui/fn-hasIcon.md) | function | `(name: string): boolean` | Whether the icon atlas has an icon of this name (components draw a fallback otherwise). |
| [`og.ui.seconds`](ui/fn-seconds.md) | function | `(): number` | The UI's clock in seconds: frames built over the tick rate (simulation time, never the wall clock). |
| [`og.ui.frameDirection`](ui/fn-frameDirection.md) | function | `(): string` | The writing direction of the frame being built, `ltr` or `rtl` (og.i18n's locale sets it): code that draws its own arrows, chevrons or progress along a line mirrors them by it; layout mirrors rows an… |
| [`og.ui.frameTheme`](ui/fn-frameTheme.md) | function | `(): UiTheme` | The style values of the frame being built: og.ui.theme without the world, for code that only builds UI (the components and patterns). |
| [`og.ui.frameLayout`](ui/fn-frameLayout.md) | function | `(): UiLayout` | The resolved UI layout of the frame being built: og.ui.layout without the world, for ScreenStage, HudStage and layout hooks. |
| [`VirtualCursorDesc`](ui/type-VirtualCursorDesc.md) | desc struct |  | A pad's virtual cursor (docs/ui.md §2.1). |
| [`og.ui.setVirtualCursor`](ui/fn-setVirtualCursor.md) | function | `(desc: VirtualCursorDesc \| null): void` | A pad's virtual cursor, for a screen built for the pointer (a map, a shop grid, a strategy HUD) played on a pad: pad 0's left stick moves it instead of the focus, slowing and sticking over controls; … |
| [`VirtualCursor`](ui/type-VirtualCursor.md) | struct |  | Where a pad's virtual cursor is. |
| [`og.ui.virtualCursor`](ui/fn-virtualCursor.md) | function | `(): VirtualCursor \| null` | The virtual cursor as the last frame left it; null when none is declared. |
| [`og.ui.feedback`](ui/fn-feedback.md) | function | `(event: string, rise: number): void` | Play a UI event's feedback (docs/ui.md §3.1): the style pack's pack-wide sound for it (pack.json `sounds`, or og.ui.configure's; confirm and back fall back to press), one of its clips at random with … |
| [`og.ui.setHaptics`](ui/fn-setHaptics.md) | function | `(intensity: number): void` | The player's haptic strength (a settings screen's vibration slider or switch): 0 turns the UI's haptics off, 1 (the default) plays the style's patterns as set; between scales them. |
| [`og.ui.tick`](ui/fn-tick.md) | function | `(): number` | Frames the UI has built: its clock, for animations by the tick. |
| [`og.ui.previewViewport`](ui/fn-previewViewport.md) | function | `(world: World, viewport: Viewport \| null): void` | Lay the UI out for another play surface (a phone in portrait at 3x, a notch) until cleared with null: for headless previews and playtests of responsive layouts. |
| [`Cursor`](ui/type-Cursor.md) | enum |  | The pointer's shape over an element (CSS cursor's keywords, CSS UI 4 §5.1, docs/ui.md §2), inherited by its subtree. |
| [`Notation`](ui/type-Notation.md) | enum |  | How a number is written. |
| [`NumberFormatDesc`](ui/type-NumberFormatDesc.md) | desc struct |  | How og.ui.formatNumber and the counters write a number. |
| [`og.ui.formatNumber`](ui/fn-formatNumber.md) | function | `(value: number, format?: NumberFormatDesc): string` | A number written in a notation: grouped, compact, idle letters, scientific or engineering, with a sign, prefix and suffix and the locale's separators, and past 1e308 through its exponent. |
| [`VectorArt`](ui/type-VectorArt.md) | handle |  | A cooked SVG subset from a TS file.vector declaration, loaded by og.load.vector. |
| [`UiMaterial`](ui/type-UiMaterial.md) | handle |  | A custom UI material resource (a `file.uiMaterial` declaration) from og.load.uiMaterial. |
| [`VectorArt()`](#column-VectorArt) | column kind |  | A VectorArt handle field (0 is none): a vector handle og.load.vector answered. |
| [`UiMaterial()`](#column-UiMaterial) | column kind |  | A UiMaterial handle field (0 is none): a UI material handle og.load.uiMaterial answered. |
| [`UiSource`](ui/type-UiSource.md) | interface |  | A store's stable checkpoint identity. |
| [`UiCollectionDesc`](ui/type-UiCollectionDesc.md) | struct |  | A keyed collection's identity rule. |
| [`UiScope`](ui/type-UiScope.md) | interface |  | Named presentation stores for one world, following the svelte/store contract: the TSX UI reads them. |
| [`og.ui.scope`](ui/fn-scope.md) | function | `(world: World, id: string): UiScope` | Named svelte/store-compatible presentation data, owned by TypeScript on the same signals graph as TSX. |
| [`UiHostTag`](ui/type-UiHostTag.md) | enum |  | A retained UI node kind. |
| [`UiEventKind`](ui/type-UiEventKind.md) | enum |  | Events dispatched by the retained UI to TSX handlers. |
| [`UiCreateOp`](ui/type-UiCreateOp.md) | struct |  | A node creation. |
| [`UiTextOp`](ui/type-UiTextOp.md) | struct |  | Text, class or inline style on a node. |
| [`UiPropOp`](ui/type-UiPropOp.md) | struct |  | A node property. |
| [`UiMaterialBinding`](ui/type-UiMaterialBinding.md) | struct |  | A loaded custom UI material and its explicit parameter overrides. |
| [`UiMaterialOp`](ui/type-UiMaterialOp.md) | struct |  | Set or clear a node's custom material. |
| [`UiListenOp`](ui/type-UiListenOp.md) | struct |  | An event subscription. |
| [`UiInsertOp`](ui/type-UiInsertOp.md) | struct |  | Attach a child; before 4294967295 appends it. |
| [`UiRemoveOp`](ui/type-UiRemoveOp.md) | struct |  | Detach a child. |
| [`UiNodeOp`](ui/type-UiNodeOp.md) | struct |  | A node identity. |
| [`UiControlOp`](ui/type-UiControlOp.md) | struct |  | Drive one retained touch control through its normal action-map zone. |
| [`UiStringsOp`](ui/type-UiStringsOp.md) | struct |  | A component string table. |
| [`UiOp`](ui/type-UiOp.md) | union |  | An ordered mutation of the retained tree. |
| [`UiFiredEvent`](ui/type-UiFiredEvent.md) | struct |  | A UI input event, dispatched by node identity. |
| [`UiPatch`](ui/type-UiPatch.md) | struct |  | The renderer's OGWire request. |
| [`UiPatchReply`](ui/type-UiPatchReply.md) | struct |  | The OGWire reply, including an operation refusal or a restored presentation checkpoint. |
| [`UiStoreValue`](ui/type-UiStoreValue.md) | struct |  | One named source value; derived values are recomputed, not checkpointed. |
| [`UiStoreCheckpoint`](ui/type-UiStoreCheckpoint.md) | struct |  | Presentation source values, encoded and restored by the TS signals graph. |

## Column kinds

Each is a factory, `VectorArt(value?, options?)`, that makes one field of a component or resource layout.

| Column | Value | Typed array | Stride | Doc |
|---|---|---|---|---|
| <a id="column-VectorArt"></a>`VectorArt` | `VectorArt` | `Uint32Array` | 2 | A VectorArt handle field (0 is none): a vector handle og.load.vector answered. |
| <a id="column-UiMaterial"></a>`UiMaterial` | `UiMaterial` | `Uint32Array` | 2 | A UiMaterial handle field (0 is none): a UI material handle og.load.uiMaterial answered. |

```rust
/// A VectorArt handle field (0 is none): a vector handle og.load.vector answered.
#[og::column(array = Uint32Array, stride = 2, value = VectorArt)]
pub struct VectorArt;
```

<sub>Module `ui` line 800</sub>

```rust
/// A UiMaterial handle field (0 is none): a UI material handle og.load.uiMaterial answered.
#[og::column(array = Uint32Array, stride = 2, value = UiMaterial)]
pub struct UiMaterial;
```

<sub>Module `ui` line 804</sub>
