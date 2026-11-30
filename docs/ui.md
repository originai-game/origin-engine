# Game UI contract

The engine UI is retained TSX, laid out and drawn by `og-ui-next` through the
renderer on both hosts. In the browser it stays in the Worker. Exact props
and operations live in [`src/ui/types.ts`](../packages/engine/src/ui/types.ts)
and the [generated API](../packages/knowledge/wiki/index.md); implementation
boundaries are in [CONVENTIONS](../crates/og-ui-next/CONVENTIONS.md).

## 1. Scope and ownership

- Core owns elements, layout, text, input, focus, scrolling, motion and accessibility.
- The built-in TSX library owns controls, layout primitives, presentation patterns and screens.
- Checked `file.pack`, `file.theme` and `file.layout` declarations own visual treatment, feedback and responsive spatial topology.
- Games own content, domain validation and the gameplay consequences of UI intents.
- The platform owns accounts and money, reached through providers, not UI internals.

UI presentation is outside the simulation hash. `og.input.intent` carries UI
actions into game rules; UI rendering never decides an outcome.

## 2. Composition contract

### 2.1 Retained authoring model

Components are explicit imports from `@origingame/engine/ui` and its component
and screen subpaths. PascalCase primitives include `View`, `Text`, `Image`,
`Icon`, `Scroll`, `Input`, `Line` and `Particles`; control flow includes `Show`,
keyed `For` and `Switch`/`Match`. There are no HTML tags, Svelte documents or
game stylesheet cascade.

A component function runs once. Read reactive props in JSX, accessors or memos,
not one-time local copies. `mount(world, Component, props, { layer })` returns
an unmount callback. Layers are `hud`, `menu`, `modal`, `popover`, `toast`,
`tooltip`, `system`; a layer does not imply gameplay pause.

Register UI in `og.game`'s `ui(world)`, after gameplay `start`, not per tick.
Named `og.ui.scope` stores follow writable/readable/derived subscription
semantics; `useStore` bridges them to component signal accessors. Stable store
IDs support re-registration after reload. Local signals belong to the mount.
Named stores and TSX run entirely on the same TypeScript signals graph.
World and probe checkpoints preserve named source values as generated OGWire;
restore batches their updates and recomputes derived values before notifying
subscribers. Local mount signals are not checkpointed. The retained tree's
operations, events, refusals and material bindings also use IDL-generated OGWire.

`onPress`, pointer, focus, key, change and gesture handlers use `UiEvent`, not
DOM events. Controlled inputs use `value` and `onChange`; `onAction` receives
named actions at focus. Import checked locale declarations and use `t` and the
formatters rather than concatenating translated fragments.

`StrategyMinimap` is a named semantic group, including its unit and alert
markers and normalized camera rectangle. With callbacks it publishes
`navigate` and `ping`; their probe `act` value is `"x y"`, clamped to 0..1.
The game owns the camera and pings. Primitive agent arguments declared
`point` take exactly two finite numbers as `"x y"`, passed to the API as
`[x, y]`; malformed arguments call no method.
`StrategyMinimap.viewport` owns the camera rectangle's paired opaque edges,
so it remains readable over both light and dark map content without a fill.
`StrategyMinimap.marker` owns a paired opaque halo outside unit/resource
markers, retaining their kind colours and shapes over map details.
Alert rings exist only for the supplied keyed pings; the game removes them.

`TouchControls` and `ActionButton` compose `TouchPrimitive`. `TouchControls`
fills its box (the HUD): a floating move stick whose zone is its side of the
screen (`Touch.zone`), the ring coming from its rest (`Touch.rest`) to where
the thumb lands, or a fixed stick or d-pad; and the action cluster in the
other corner: one `primary` button, `skill` buttons on an arc round it and
`quick` moves (jump, dodge, sprint) on an outer arc, placed by the pack's
`orbit-[from,step]` slots (`Touch.arc`, `Touch.arc-quick`,
`Touch.arc-cancel`), each arc's radius its `gap-touch-arc*` space step. Buttons are icons on translucent faces with a cooldown
sweep and seconds, a charges badge and an ultimate's energy ring. A button
with `aim` feeds that two-axis action while dragged, out to its aim ring; let
go over the cancel target (`touchCancel`, `#id-cancel`), its action releases
with `ActionState.cancelled`. Look is a drag pad or a floating stick over the
cluster's side; drags that start on a button, stick or d-pad are theirs. Sizes
are the `size-touch-*` theme steps in points, with `-sm` steps for a phone
held upright; no length in the component is a number. The subtree is drawn in the dark scheme over the scene.
Sticks and d-pads publish `vector` (`"x y"`, normalized deflection before
their dead zone, x right/y up) and `release`; look pads take CSS pixels per
tick instead. Buttons publish `hold` and `release`, not click activation; an
aimed button also `vector`, its aim. Inputs stay held until release, hiding,
disabling, unmounting, action/kind replacement or modal blocking. A real
pointer holding the same zone takes precedence; semantic release clears only
the semantic source. Values flow through the normal action map, including
dead zones, d-pad quantization, contexts and held timing. Current sampled
vectors and button pressed states are semantic readouts.
With `TouchControls id="thumbs"`, child IDs are `thumbs-move`, `thumbs-look`,
`thumbs-action-<action.id>` and `thumbs-cancel`; a standalone ActionButton
accepts its own ID. `TouchControls` applies `p-hud` outside a `HudStage`;
inside one it inherits the stage's safe area. `inset` explicitly overrides this.

`HudEditorScreen`, `HudLayout` and `HudPlace` place each `HudRegion` by a
semantic anchor `zone` (`UiHudZone`: `top-start`, `top-center`, `top-end`,
`center-start`, `center`, `center-end`, `bottom-start`, `bottom-center`,
`bottom-end`, `floating`) plus CSS-pixel offsets (`offsetX`, `offsetY`) inside
the `p-hud-gutter-hud` safe/ultrawide stage so HUD regions keep their corner or edge
across desktop, ultrawide and 9:16 portrait viewports. Regions publish
`position` (`"offsetX offsetY"` CSS px relative to the active zone anchor,
snapped to the drag grid) and `anchor` (a `UiHudZone` name). Both request
`onRegionChange`; the game must pass the updated region back. Without that
callback, regions remain selectable but publish no position or anchor action.
Their semantic value is the current zone and offset, not a pending request.
With screen `id="layout"`, a region target is `layout-region-<id>`.
`serializeHudLayout` / `deserializeHudLayout` persist `{ id, label, zone, offsetX, offsetY, width, height, scale, opacity, hidden }`.
The HUD inspector stays within its dock; narrow layouts stack the selected
region's controls and let sliders fill their rows. Its empty-selection hint
wraps within the panel. Short layouts give the heading and footer their own
rows. Pack slots still own all inspector treatment.
The inspector leaves room around slider thumbs, readouts and focused controls.
`SwitchPrimitive.Range` paints `Switch.range` inside `Switch.track`, behind
`Switch.thumb`; checked fill never replaces the track's edge. Theme frame
dimensions separate `switch-art` (the frame) from `switch-fill` (checked ink).
`AmmoCounter`'s active reload bar is a named progressbar with range 0..1,
matching its clamped fill; negative or absent reload progress removes the bar.
Neither semantic surface changes the existing pack art.

`SplitView` reports `(event, ratio)` for pointer, keyboard and semantic
`set`/`increment`/`decrement`; the game passes the requested ratio back.
Its separator range is 0..1 of the pane room excluding the divider, with
0.01 steps. No callback disables resizing and withdraws its agent actions.
Both panes and the divider share one clipped interior, inset by `Panel.body`
inside `Panel.frame`; neither pane paints an independent card. Both panes are
`@container` roots so child panels respond to pane width.
`SplitView.divider` owns an opaque well paired with `SplitView.grip` ink;
read-only dims only the grip, not its contrasting ground.
`og.ui.nodeRect(world, ref.id)` reads last-painted retained-node bounds in
UI input units, or null before layout/while hidden/after removal. It does
not force layout or flush operations, and is presentation-only.

`NodeGraph`, `RpgWorldMap` and `FlowChartScreen` use `ViewportPrimitive`,
composed with `createViewport`. Their named, focusable viewport group exposes
current zoom and pan, with `pan` (absolute `"x y"` UI-pixel offsets) and `zoom`
(absolute scale) only when `onViewportChange(event, {x, y, zoom})` exists.
The game passes that value back as `panX`, `panY` and `zoom`; there are no raw
grab/release or delta callbacks. Drag, wheel, pinch and arrows/plus/minus use
the same callback. Read-only viewport groups retain their interactive nodes
and markers. `minZoom`/`maxZoom` default to 0.25/4; `panStep` defaults to 48 UI
pixels. Zoom is about the graph's centre or map's start corner, except a pinch
uses its focal point. Pan offsets are physical UI axes, not RTL text direction.

`NodeGraph` fits each logical axis around measured node and caption boxes;
captions reserve their word-minimum width and links use the same piecewise mapping
as node centres. It never compresses those boxes to fit: oversized graphs
remain pannable at readable type size. `NodeGraph.caption` owns the caption's
opaque well and ink, including locked labels; `FlowChart.heading` owns the
chart heading ink, `Flow.hotspot` (`inspect`, `inspected`) owns film hotspots,
and `Flow.timing-track`, `Flow.timing-zone` and `Flow.timing-cursor` own timing
QTE bars. Back retains the button pack's paired ground and ink.

`onLayout` reports the first layout and changes to a node's parent-relative
border box in `event.bounds`, before transforms. Op replies measure with the
frame's layout settings, so the existing bounded TS flush loop settles handler
updates before painting. Display-none/invisible subtrees report again when
shown; opacity does not suppress measurement. Other events have null bounds.
These measurements use the IDL-generated `UiRect`, not a string codec; pan/zoom
does not feed back into layout sizing. `nodeRect` remains the separate
last-painted surface query.

Text is shaped and laid out by `og-text`. Nested Text spans and inline icons or
images form paragraphs. Text editing and accessibility use the host bridge:
the web shell supplies browser text input and an accessibility mirror; native
preview supplies AccessKit updates to the host's adapter
([shared frames](design.md#26-renderer)).

### 2.2 Responsive layout system

Spatial topology is separated from component TSX and visual skins through three
layers: responsive utilities, declarative `file.layout` assets and layout
primitives.

- **Dual-track insets**: `p-safe[-*]`, `px-safe[-*]`, `pt-safe[-*]`, `top-safe[-*]`,
  `inset-safe[-*]` (and margin equivalents) track raw device safe-area insets
  plus the player shell's covered control; `p-hud[-*]`, `px-hud[-*]`,
  `top-hud[-*]`, `inset-hud[-*]` add ultrawide aspect capping (configured by
  `hud.maxAspect`, default `16/9`). Both are evaluated dynamically on resize
  and inset changes without regenerating class strings.
- **Unified device breakpoints and container queries**: `phone:`,
  `phone-portrait:`, `phone-landscape:`, `tablet:`, `desktop:` and `ultrawide:`
  match `Viewport.breakpoint()` / ultrawide aspect across CSS and runtime;
  device decisions use those variants. `@container` and named
  `@container/<name>` mark container-query ancestors; `@sm:`, `@max-sm:`,
  `@md/panel:` and `@[400px]:` resolve against the nearest matching ancestor's
  laid-out width in zero steady-state frame allocations. Built-in component
  bodies use `@max-reflow/name:`; pack `theme.container.reflow` owns that
  arrangement threshold independently of density.
- **Density-scaled lengths**: pack `theme.space` and `theme.size` entries are
  fixed points or complete `{ compact, comfortable, touch, pad }` tables,
  optionally scheme-paired. `gap-md`, `p-panel`, `size-ability`,
  `min-h-control` and `pb-safe-gutter` read those scales. Explicit layout
  density wins; `auto` selects touch for a coarse pointer, otherwise compact
  below 600 px wide or 500 px high, comfortable otherwise. Container queries
  change arrangement independently. Targets use `touch` or `control*`, icons
  use `icon*`, dots use `dot*`, bars use `meter*`, rules use `line*` or
  `indicator`, and panels use `pane-*`; packs can restyle each role.
  `og check` reports OG9119 for a raw numeric dimension or offset or an
  arbitrary length bracket in a class (`class`, `classList`, `*Class` props,
  the `const` strings they name and `definePrimitive` slot defaults), and for
  a constant px/rem/em or bare-number length in a `style` object. Zero, full,
  fractions, intrinsic constraints and spacing-scale padding, margins and gaps
  stay valid; data-driven geometry stays in style expressions.
- **Declarative layouts (`file.layout` and `@layouts/*`)**: Checked `file.layout`
  content declarations cook to `og.UiLayout` blobs and compose in order:
  engine defaults → active theme/pack layout → configured layout
  (`project.ts` `ui.layout` or `og.ui.configure({ layout })`). Each layer
  sets optional `extends`, `density` (`auto`, `compact`, `comfortable`,
  `touch`, `pad`), `hud` (`maxAspect`, `margin`, `gap`, `touchClearance`,
  per-slot `zone`/`order`/`gap`/`align`/`direction`/`compact`/`scale`/`opacity`/`hidden`
  with per-breakpoint `overrides`), `screens` (`arrangement`, `measure`,
  `padding`, `gap`, `showAside`, `showFooter` with per-breakpoint `overrides`)
  and `variants` (pack slot overrides). Five topology presets ship under
  `@layouts/standard`, `@layouts/corners`, `@layouts/docked-bottom`,
  `@layouts/editorial` and `@layouts/compact-mobile`. Theme packs may also pick
  a `layout` dimension (`rail`, `centered`, `arcade`, `compact`) and `density`.
  Runtime code loads project or preset layouts with `og.load.layout` and reads
  the active resolved layout with `og.ui.layout` / `og.ui.frameLayout`.
- **Reactive hooks and layout primitives**: `useViewport()`, `useLayout()` and
  `useHudSlot(name)` expose reactive viewport and resolved-layout signals inside
  components. `<ScreenStage screen="...">` wraps full-screen UI with `p-hud`
  insets, breakpoint-driven arrangement (`rail-start`, `rail-end`, `center`,
  `split`, `bottom-stack`, `sheet`), width measure, and in-flow `header`,
  `aside` and `footer` slots. `<HudStage>` and `<HudDock slot="...">` dock HUD
  widgets into nine semantic zones plus a `floating` layer and clear on-screen
  `touch` controls according to `hud.touchClearance` (`stack`, `inset`,
  `overlay`). The connected shell's optional third `mountShell` callback feeds
  `HudStage.touch`; kit HUD content and touch controls share its safe band.
  The default phone-landscape topology places vitals and abilities at the top
  start, banner and ammo at the top centre, and Pause and radar at the top end,
  leaving the measured touch band clear without hiding readouts.
  Portrait top zones share a wrapping row; lower zones remain stacked.
  Centre docks fill the remaining stage height. On phone landscape they use
  the shared modal sheet over gameplay instead of squeezing between the HUD
  and touch bands; `HudDock.onClose` reports scrim, back and downward-swipe
  dismissal to the game, which owns panel visibility.
  World `InteractionPrompt` anchors clamp to the device safe area with at least
  a 24px gutter and a matching maximum width; `clamp={false}` opts out.
  Shared world-anchor placement avoids visible `data-anchor-obstacle` boxes;
  HUD bands, docks and touch bands mark their occupied bounds. A colliding
  anchor moves to the nearest free safe position, including below or beside
  its target, and hides only when none fits. UI-node popups are unchanged.
  `<AdaptiveSplit>` switches two panes from stacked to side-by-side
  at a container-query breakpoint (`@sm`..`@xl`). `<Stack>`, `<Inline>`, `<Grid>`
  and `<Overlay>` supply pack-owned `Layout.*` flow/spacing. Content retains
  CSS automatic minima; `@Layout.fill` shares bounded room, `@Layout.pane`
  retains an intrinsic basis, `@Layout.action` shares an action row without
  losing its content width or minimum height, and `@Layout.text` bounds labels. Grids keep
  intrinsic implicit rows; `@Layout.equal` selects equal rows. `Scroll` owns
  a shrinkable `Layout.viewport` around a nonshrinking, intrinsic-width `Layout.document`:
  `class` sizes/decorates the viewport and `contentClass` arranges its children.
  AdaptiveSplit owns its bounded tracks and pane minimums. Named size roles
  cover controls, rows, icons/glyphs, art/tiles, actions and screen panes;
  ordinary gaps and padding remain on the spacing scale. Menu labels select
  named type steps from their `@container/menu` width rather than the viewport's
  orientation. Stage rule spacing precedes pack/layout variants and caller
  classes. Screen measure bounds header, body and footer consistently.
  `useDockedHudSlot()` returns the enclosing dock's resolved slot accessor, or
  undefined outside a dock. Widgets consume compact mode without applying scale,
  opacity or safe insets again. Shell Pause and kit widgets share one registry.

## 3. Style contract

### 3.1 Tokens and literal values

Tailwind v4.1 utility strings resolve to typed class records against the active
pack. State uses props, `data-*`, `classList` and variants such as `hover:`,
`focus-visible:` and `disabled:`. `og check` rejects unknown utilities,
unsupported inline style properties and data variants whose state carrier
cannot match (OG91xx). Literal design values are allowed.

Built-in components use named theme steps and roles for colour, type, spacing,
shape, shadow, motion, sound and haptics. `packClass(component, slot, variant?)`
adds pack artwork and feedback after structural classes. A slot that paints a
ground owns its paired ink. Small scene-overlay text needs a plate; an artwork
frame owns its edge and must not receive a second border.
`Panel.frame`, `Chip.frame` and `Plate.frame` own their padding. Choose `Plate.frame.tight` for a small counter, `.tag` for a caption
strip or `.flush` for edge-to-edge imagery; packs own each variant's room.

A pack theme's `size` scale names squares: `size-touch-primary` is the
theme's `touch-primary` side in points (the default pack's are the
`--size-*` tokens). `orbit-[from,step]` seats an element's shown children,
which should be `absolute`, on a circle round its centre: child `i` at
`from + i * step` degrees (0 right, 90 up), its edge the element's `gap-*`
clear of its inscribed circle, so the radius is a theme space step; layout, paint, hit testing and touch zones all
read the seat, and variants pick one per breakpoint.

`animate-[name_duration_delay]` stages an existing keyframe with explicit
duration and optional delay (`animate-[stamp_420ms_180ms]`). It keeps the
keyframe's easing and iteration count. `duration-*` and `delay-*` affect
transitions, not keyframes. `zoom` enters from 0.2× through a 1.25× overshoot;
`fade-out` exits to transparent without moving, holding its final pose. Reduced
motion retains opacity timing but removes `zoom`'s scaling.

### 3.2 Packs and schemes

The project names its pack and optional layout in project.ts's `defineProject`, independent of its look:

```ts
ui: { pack: "@themes/candy", layout: "@layouts/standard", seeds: { primary: "#2f9c8a" } }
```

`pack` is `@themes/<slug>`, `@styles/<slug>` or `ref("<pack>")` for a
project pack; `layout` is `@layouts/<slug>` or `ref("<layout>")` for a
project `file.layout`; `seeds` are UiSeeds' names in sRGB `#rrggbb` over the pack's own.
Any field may be left out; without `ui` the game uses the default pack and baseline
layout in its own colours. The engine gives them to og.ui.configure before
GameDesc.start, so the game's own configure calls merge over them; a look never
changes the UI. A built-in pack or layout is bundled when project.ts or the
game's code (`og.load.style("@themes/neon")`, `og.load.layout("@layouts/editorial")`)
names it. The generated default pack is layered with that pack's exact canonical ID.
Themes resolve `extends`, ordered mixins and local values, then compile to a
pack and generated art. Runtime configuration can change style, layout, scheme and
seeds without reparsing a document. `scheme-dark`/`scheme-light` fixes a subtree
for scheme-specific art. Nine-slice art, materials, emitters, icons, fonts and
feedback travel with their owning pack and licences.

A focus ring takes the focus colour of the ground its control stands on, not of
the page's scheme alone. The ground is the nearest surface under the control: an
ancestor that paints one or names a scheme (`scheme-*`), or a backdrop, an
earlier sibling laid across its parent (`absolute inset-0`) that paints one. A
fill, gradient or art counts as a surface when it covers at least half of what
is behind it; a thinner scrim leaves the ground what it was. A control with no
surface under it stands bare over the scene, which no scheme lightens, and wears
the dark scheme's colour in a light page too.

### 3.3 Pack assets

`packages/design/tokens/*.css` is token source, not a game stylesheet. It
generates the default pack and tokens JSON; commands and drift checks are in
the [design package](../packages/design/README.md).

Checked pack `materials` and `emitters` map kebab-case slot names to canonical
`ui-material` and `particles` references, shared or paired by `light` and `dark`.
`material-<name>` applies a subtree shader; `emitter-<name>` selects a
`Particles` resource. Both accept state variants and follow subtree schemes.
`material-none` and `emitter-none` clear class-selected effects. Explicit node
props override pack effects; removing a prop returns to the pack. An explicit
emitter of zero suppresses particles. Material parameters use the resource's
tuned defaults; explicit material bindings retain their own parameters.
Changing an emitter restarts that node, not other effects. Reduced motion
suppresses particles. `Celebrate.confetti`, `.embers`, `.sparks` and `.firework`
select Celebration's resources. Each built-in pack supplies its own emitters
and `celebrate-light` material. `Celebrate.backlight` and `.impact` dress the
radial light. `.badge`, `.value`, `.crest` and `.title` dress the protected
foreground. `.heading` owns the heading's entrance and optional plate; `.title`
and `.value` clear their text before the crest and scene dim exit. Pixel,
Fantasy and Cartoon protect the heading with their pack's header artwork.
Neon uses its opaque-backed plate to keep circuit rays clear of the heading.
`.crest` selects the shaped opaque artwork
(`nine-celebrate-crest`), not an icon. `.light` stages the backlight's entrance,
`.flash` and `.shockwave` select the impact emitters, `.scrim` dims the scene
and `.stage` holds and exits the composition. All light and particles draw
behind the opaque level badge. UI particles draw the emitter's `trail` from
the shared simulation's path history; its lifetime, width and head setting
apply in UI pixels under the node's clip, transform, ink and blend mode.

`Flourish` selects its fourteen emitters through its `charge`, `charge-glow`,
`coin-glints`, `coins`, `flash`, `glints`, `column`, `motes`, `rays`, `rise`,
`shards`, `ring`, `twinkle` and `wash` slots. Each built-in pack owns their
resources. `Flourish.target` supplies an opaque foreground above every
effect, including collection flights; `.pose.reveal` gathers before the
240ms burst and `.pose.purchase` confirms a purchase. `.aura`, `.edge` and
`.sheen` dress a highlighted target's perimeter without covering its text.
`.glow` (and its rarity variants) and `.spark` select the pack's emitted-light
palette, not the scheme's contrast-adjusted text inks.
The `fx-*` colours stay bright in either scheme. `.beam` fades the column
inside three target heights; the purchase's mirrored fountain shrinks and
fades near its target instead of falling through the viewport.

### 3.4 Font packs

Script packs under `templates/fonts/` install checked content declarations and
raw font/dictionary files together. `og add font` and creation language choices
install them without overwriting conflicting roots. `file['font-extension']`
declares faces and dictionaries; `extension.json` is discovery metadata.
Faces and dictionaries ship on demand. Missing dictionaries or glyphs warn;
adding one font must not alter another font's cooked output, charset or mode.
Preserve the pack's licence files.

## 4. Shipped catalogue

The [component barrel](../packages/engine/src/ui/components/index.tsx),
[component catalogue](../packages/engine/src/ui/components/README.md) and
[screen catalogue](../packages/engine/src/ui/screens/README.md) locate the
built-ins. Their props are defined in their TSX sources; do not maintain a
second signature catalogue here. `og add ui` and `og add screen` copy built-in
sources and locale tables into a game as project-owned code.

## 5. Package lifecycle

`og api` discovers UI resources; `og inspect ui`, `og preview ui` and `og add ui`
measure, preview and copy them. Command help owns the options.
Content dependencies, art and licences cook with their declarations.
Engine UI changes belong in the shared component; a game ejection belongs to
the game. Packs restyle components without importing game state.

## 6. Acceptance and debugging

Component fixtures provide representative states for `og preview ui` and the
gallery. Inspect light/dark schemes, desktop/phone layouts, keyboard/pad/touch
input and non-default states as applicable. Text must remain readable over
the actual scene. Motion is interruptible and respects reduced motion.
Missing-art placeholders are not finished art. Frames are judged for quality,
not distance from a reference; new pack art needs owner sign-off.

`og inspect ui` and `og preview ui` cross screens, styles, layouts, breakpoints, locales and text scales. `--layouts` takes comma-separated canonical IDs (`@layouts/standard,base/ui/hud`), loaded with `og.load.layout` and applied with `og.ui.configure` to each fresh cell; omitting it keeps the game's layout. The default breakpoints include `ultrawide` (2560×1080, DPR 1), alongside desktop, phone portrait/landscape and tablet; `desktopHd` is also available explicitly. Reports identify each layout, and previews write a separate sheet per screen/style/layout combination. `--film` uses the first layout, as it uses the first screen/style/breakpoint/locale. Command help owns the remaining options.

The development UI debugger exposes the retained tree, warnings, layout and
style provenance. `og inspect ui` inspects elements, focus order, overlaps, drawn
text lines, fills and draw commands from `og-ui-next`'s retained paint arena.
Probe `pickUi` identifies a visible or interactive element,
its rectangle and source/rules; empty layout containers are not pick targets.
Tooling changes runtime memory, not author source.

Semantic `activate` on a hold-to-confirm control starts its real UI timer;
it never skips the duration. The node's `hold` reports duration, progress and
active state. `release`, Escape/back, focus loss or becoming unavailable
cancels an assistive hold. Completion fires once and releases it automatically;
physical pointer and confirm-key holds retain their own release sources.
HoldButton and the QTE HOLD button share `Hold.button`, `Hold.track` and
`Hold.fill`: reserved label space and an inset accent bar inside the painted
face. Packs own its spacing, track and fill; the key's time ring is separate.
QTE countdowns show a localized percentage and expose Time remaining as a
progressbar while active. The game sets `remaining`, `urgent` and the result
state; urgency chooses no threshold or outcome. `Qte.key` state variants pair
the cap ground and ink, and the
countdown's track and fill inherit that ink. Resolved, waiting and unavailable
caps show their state treatment without a live countdown.
