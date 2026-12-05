# Game UI contract

The engine UI is retained TSX, laid out and drawn by `og-ui-next` through the
renderer on both hosts. In the browser it stays in the Worker. Exact props
and operations live in [`src/ui/types.ts`](../packages/engine/src/ui/types.ts)
and the [generated API](../packages/knowledge/wiki/index.md) (`og api show`);
implementation boundaries are in §7.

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
and screen subpaths: PascalCase primitives (`View`, `Text`, `Image`, `Icon`,
`Scroll`, `Input`, `Line`, `Particles`, ...) and control flow (`Show`, keyed
`For`, `Switch`/`Match`). There are no HTML tags or game stylesheet cascade.

A component function runs once; read reactive props in JSX, accessors or
memos, not one-time local copies. `mount(world, Component, props, { layer })`
returns an unmount callback. Layers are `hud`, `menu`, `modal`, `popover`,
`toast`, `tooltip` and `system`; a layer does not pause gameplay.
`<Portal layer="popover">` keeps its reactive owner and world while mounting
outside its parent's clipping and stacking context. Dialogs, sheets, selects
and popovers use it for their overlays.

Register UI in `og.game`'s `ui(world)`, after gameplay `start`, not per tick.
Named `og.ui.scope` stores have writable/readable/derived semantics and stable
IDs; `useStore` bridges them to component signals. A store keeps what a write
leaves unchanged: writing an equal value notifies no one and saves no
checkpoint, and a changed value's unchanged parts stay the same objects.
`useStore` follows an object store's fields apart, so a system may publish
its whole view model every tick and only what reads a changed field runs
again. World and probe checkpoints
save named source values and recompute derived ones on restore; local mount
signals are not checkpointed. Tree operations, events and measurements cross
the boundary as IDL-generated OGWire.

`ErrorBoundary` handles both initial evaluation and later reactive errors;
its `reset` disposes the fallback before rebuilding children. Collection
`patchAll` validates the whole update before publishing once. Store values
may transition to and from null; a non-null initial value constrains the
kind of non-null updates.

Handlers (`onPress`, pointer, focus, key, change, gesture) receive `UiEvent`,
not DOM events. Controlled inputs use `value` and `onChange`; `onAction`
receives named actions at focus. A screen's footer `HintBar` shows the
actions it answers; a hint with `onPress` (Apply on `details`, a
pointer-only Revert) is also a button, and on touch only those show.
`onFocus` and `onBlur` on a container fire as the focus crosses its edge
(a row hears the focus reach its control).
Use checked locale declarations with `t` and
the formatters rather than concatenating translated fragments.
Pointer boundaries use `onPointerEnter` / `onPointerLeave`. `onScroll` carries
typed `event.scroll` viewport and content extents from initial layout onward;
`event.x` / `event.y` are offsets. `Line.points` is a flat array of x/y pairs,
sent as typed vertices over OGWire, not a delimited string. Password values
are absent from semantic exports. `onLayout` reports a node's laid-out
`event.bounds`, before its first paint and whenever they change; one layout
pass's events run in one batch.

A long list makes only the items near its view: `createVirtualizer` reads
the scroller's `onScroll` and answers the range to make, and `ListWindow`
renders that range in place of a `For`, inside the list's own column or
grid, with a space of the measured height before and after. Rows take their
size from their classes and are measured through `onLayout`; a grid's lanes
are read from its first row. `List` is the fixed-row form.
`LeaderboardScreen`, `RpgBackpack`, `Chat`'s log and the
Inspector's tree use it.

Interactive components that change a value (`HudLayout`,
`HudPlace`, `ViewportPrimitive` users such as `NodeGraph`, `RpgWorldMap` and
`FlowChartScreen`, `StrategyMinimap`) are controlled: they report the requested
value through a callback (`onRegionChange`, `onViewportChange`, ...) and the
game passes it back. Without the callback they are read-only and publish no
agent action for it. Semantic agent arguments declared `point` take two
finite numbers as `"x y"`; malformed arguments call nothing.

`TouchControls` (move stick or d-pad, look pad, action cluster) and
`ActionButton` compose `TouchPrimitive`. Their sizes and arc placement come
from the pack's `size-touch-*` and `gap-touch-arc*` steps and `Touch.*` slots;
the subtree draws on the stage roles, which read over the scene. Sticks publish `vector` and `release`;
buttons publish `hold` and `release`. Values flow through the normal action
map. With `TouchControls id="thumbs"`, child IDs are `thumbs-move`,
`thumbs-look`, `thumbs-action-<action.id>` and `thumbs-cancel`.

Semantic `activate` on a hold-to-confirm control starts its real timer and
never skips the duration; release, back, focus loss or becoming unavailable
cancels it.

Built-in components, genre ones included, draw what the game tells them and
report intents with stable row keys; they never compute a rule's result.
Every figure (score, cost, damage, time, income, position), verdict (owned,
affordable, legal, claimed, unlocked) and decision arrives from the game,
formatted where it is text, and the game decides what an intent does. Genre
directories group presentation and compose the generic components; marks on
the ground (selection rings, telegraphs, paths) are `og.Decal` and
`og.render.lines`, not UI.

`onLayout` reports a node's parent-relative border box (before transforms) in
`event.bounds` on first layout and on change. `og.ui.nodeRect(world, id)`
reads last-painted bounds, or null before layout, while hidden or after
removal; it never forces layout. Neither feeds back into simulation.

Text is shaped and laid out by `og-text`; nested `Text` spans and inline icons
or images form paragraphs. Text editing and accessibility use the host
bridge: the web shell supplies browser text input and an accessibility
mirror, native preview supplies AccessKit updates
([shared frames](design.md#26-renderer)).

### 2.2 Responsive layout system

Spatial topology is kept out of component TSX and skins:

- **Insets.** `*-safe[-*]` utilities (`p-safe`, `top-safe`, `inset-safe`, ...)
  track device safe areas plus the shell's covered control; `*-hud[-*]`
  utilities also cap ultrawide aspect at `hud.maxAspect` (default 16/9).
  Both update on resize without new class strings.
- **Breakpoints and container queries.** `phone:`, `phone-portrait:`,
  `phone-landscape:`, `tablet:`, `desktop:` and `ultrawide:` match
  `Viewport.breakpoint()`. `@container` / `@container/<name>` mark query
  roots for `@sm:`, `@max-sm:`, `@md/panel:`, `@[400px]:`. Built-in
  components reflow at the pack's `theme.container.reflow`.
- **Density.** Pack `theme.space` and `theme.size` entries are fixed points
  or `{ compact, comfortable, touch, pad }` tables. Layout `density` picks
  one; `auto` selects from pointer and viewport size. `og check` reports
  OG9119 for a raw numeric length in a class or a constant length in a
  `style` object; use named steps (zero, full, fractions and data-driven
  style expressions stay valid).
- **Layouts.** Checked `file.layout` declarations cook to `og.UiLayout` and
  stack: engine defaults, then the pack's layout, then the configured one
  (`project.ts` `ui.layout` or `og.ui.configure({ layout })`). They set
  `density`, `hud` zones and touch clearance, `screens` arrangements and
  pack `variants`, with per-breakpoint `overrides`. Presets ship as
  `@layouts/standard`, `corners`, `docked-bottom`, `editorial` and
  `compact-mobile`. `og.load.layout` loads one; `og.ui.layout` and
  `og.ui.frameLayout` read the resolved layout.
- **Primitives.** `useViewport()`, `useLayout()`, `useHudSlot(name)` and
  `useDockedHudSlot()` expose reactive layout state. `<ScreenStage>` arranges
  full-screen UI with header, aside and footer slots. Its `keyArt` is a
  texture (`Screen.art` moves it), `"scene"` (the running world shows through
  under `Screen.scene`) or nothing: the pack's own backdrop, which breathes
  (`Screen.glow`) and drifts (`Screen.ambience`). Over the game its
  `veil="full"` shades the picture and `glass` frosts it (`Screen.glass`).
  `<ScreenHold>` is the held picture (`Screen.hold`: out of focus and
  drained of colour): drawn once under the screens that stand over a game
  they hold, so it stays held from one screen to the next.
  A screen has no Back button: its way back is its `back` action, shown as
  a pressable hint in its footer (`ScreenFooter` `hints`), which is the Back
  control a mouse or a finger has. The footer is the screen's legend
  (`HintBar` `stage`: type along the band `Screen.footer`). No built-in
  screen draws an action button: a menu's entries are type
  (`MenuList.entry`), a save slot or a binding acts on confirm, and every
  other action is a footer hint. The rows of a full-screen list stand on
  `Screen.ground`: nothing in a dark pack, a window in a light one.
  `defineScreenStack`
  (`@origingame/engine/ui/layout/screen-stack.ts`) keeps a game's screens as
  a stack in a saved store: `go`, `push` and `back` move it, a world state
  follows its top, and each screen's rule says what holds while it is up
  (the world's clock, the input maps, a music slot, an audio mix, the
  pointer lock), a field left out taken from the screen under it. `<HudStage>` and
  `<HudDock slot>` dock HUD widgets into nine zones plus `floating` and clear
  touch controls; `HudDock.onClose` reports dismissal and the game owns
  visibility. `<HudPlate>` is an in-play readout's ground, lighter than a
  panel: `minimal` (a shade under the figures), `tactical` (a light plate),
  `ribbon` (a strip as wide as its contents) or `emblem` (portrait-led), with
  an optional lit `accent` edge in a `tone`; the pack dresses it through
  `Hud.plate.*`, `Hud.accent.*`, `Hud.tone.*`, `Hud.tray`, `Hud.counter`,
  `Hud.label` and `Hud.divider`. World-anchored prompts clamp to the safe area and avoid
  `data-anchor-obstacle` boxes. `<AdaptiveSplit>`, `<Stack>`, `<Inline>`,
  `<Grid>` and `<Overlay>` supply pack-owned `Layout.*` flow; `Scroll` sizes
  its viewport with `class` and arranges children with `contentClass`.

## 3. Style contract

### 3.1 Tokens and literal values

Tailwind v4 utility strings resolve to typed class records against the
active pack. State uses props, `data-*`, `classList` and variants such as
`hover:`, `focus-visible:` and `disabled:`. `og check` rejects unknown
utilities, unsupported inline style properties and data variants that cannot
match (OG91xx).

The control the keys or a pad focus reads as hovered: `hover:` rules and a
group's hover apply to it, so a menu lights the same under a pointer and a
pad. One control is lit at a time, the one the player's last device chose:
in a modal the control the pointer comes over takes the focus (without its
ring; a field being typed in keeps it), and a focus move by the keys or a
pad puts the pointer to sleep, hovering nothing until it moves or presses.
A modal takes its first focus as soon as a stop in it shows, and an input
action no one around the focus lists goes to the first node in the top
modal that lists it, so a screen's `back` holds wherever the focus is. A
pack sounds its controls by event: `hover` as the pointer comes over
one, `focus` as the keys or a pad move to one (a pack without `focus` plays
its `hover`), `press`, and `error` for a press a disabled control refuses.

Built-in components use named theme steps and roles for colour, type,
spacing, shape, shadow, motion, sound and haptics, never raw lengths.
`packClass(component, slot, variant?)` adds pack art and feedback after
structural classes. Its component and slot, and a variant written as a
literal, are type-checked against `OgUi.PackSlots`: `og api gen` declares
the default pack's slots (`types/ui/pack-slots.d.ts`) and a project check
adds those of the project's packs and themes
(`.og/types/author/pack-slots.d.ts`). A variant computed at run time is a
`string` and is not checked; one the pack does not declare takes the slot's
own dressing. A slot that paints a ground owns its paired ink; small
text over the scene needs a plate; an art frame owns its edge and gets no
second border.

`surface-*` shades a box's fill on the GPU, following its corner shape:
`rim`, `bevel`, `lip`, `grain`, `brushed`, `wood`, `scanlines` and `halftone`
shade it; `brackets` (corner brackets), `filigree` (an inner hairline with
diamond studs) and `ticks` (bottom-edge ticks) draw marks in an ink of the
fill's opposite lightness. A theme's `ornament` picks `brackets` or the
filigree family to put those marks on its panels, plates and slots.

`orbit-[from,step]` seats an element's absolute children on a circle: child
`i` at `from + i * step` degrees (0 right, 90 up), its radius a `gap-*` step.
`animate-[name_duration_delay]` runs an existing keyframe with explicit
timing, keeping its easing; `duration-*` and `delay-*` affect transitions
only. Reduced motion keeps opacity timing and drops scaling and particles.

### 3.2 Packs and palettes

The project names its pack, layout and colour seeds in `project.ts`'s
`defineProject`, independent of its look:

```ts
ui: { pack: "@themes/candy", layout: "@layouts/standard", seeds: { primary: "#2f9c8a" } }
```

`pack` is `@themes/<slug>`, `@styles/<slug>` or `ref("<pack>")`; `layout` is
`@layouts/<slug>` or `ref("<layout>")`; `seeds` are UiSeeds names in sRGB
`#rrggbb`. Every field is optional. The engine applies them with
`og.ui.configure` before `GameDesc.start`, so the game's own configure calls
merge over them; a look never changes the UI. A built-in pack or layout is
bundled when `project.ts` or game code (`og.load.style`, `og.load.layout`)
names it.

Themes resolve `extends`, mixins and local values, then compile to a pack
and generated art. Runtime configuration can switch style, layout and seeds.
Art, materials, emitters, icons, fonts and feedback travel with their pack and
licences.

A theme has one palette. Its colour `tone`, `dark` or `light`, says which
kind the palette engine derives from its seeds; it is not a switch. UI drawn
straight over the scene or art uses the stage roles (`bg-stage`,
`text-stage-fg`, `stage-*`), which read over any scene in every theme.

A focus ring takes the focus colour of the nearest surface under its control
(an ancestor that paints a ground, or a full-cover backdrop); a control with
no surface under it uses the stage's focus colour.

A list has one cursor. A row that sets `focusCursor` marks the focus
itself: the control focused inside it draws no ring. `RowCursor` is the bar
behind the current row (`MenuList.indicator`, as behind a `MenuList`'s
current entry); one is drawn at a time, and it travels from the row it
leaves to the one it takes on the pack's `Cursor.glide` (a theme's motion
sets it; a stepped pack's cursor jumps).

### 3.3 Pack assets

`packages/design/tokens/*.css` is token source, not a game stylesheet. It
generates the default pack and tokens JSON; commands and drift checks are in
the [design package](../packages/design/README.md).

Pack `materials` and `emitters` map slot names to `ui-material` and
`particles` resources. `material-<name>` applies a subtree shader and
`emitter-<name>` selects a `Particles` resource; both accept state variants,
and `material-none` /
`emitter-none` clear them. Explicit node props override pack effects. Each
built-in pack supplies the resources its components' slots name (for
example `Celebrate.*` and `Flourish.*`); the slot list is in the component
source.

### 3.4 Font packs

Script packs under `templates/fonts/` install checked content declarations
and raw font and dictionary files together, through `og add font` or the
creation language choices, without overwriting conflicting roots.
`file['font-extension']` declares faces and dictionaries; `extension.json` is
discovery metadata. Faces and dictionaries ship on demand; missing ones warn.
Adding one font must not change another font's cooked output, charset or
mode. Keep the pack's licence files.

## 4. Shipped catalogue

The [component barrel](../packages/engine/src/ui/components/index.tsx) and
the [screens](../packages/engine/src/ui/screens/) locate the built-ins
(`og api find`); props, callbacks, pack slots and `fixtures` are in their TSX
sources. `og add ui` and `og add screen` copy built-in sources and locale
tables into a game as project-owned code.
`bun packages/engine/src/node/gallery.ts --only <dir>/` draws a directory's
fixtures under every pack. Full-screen layouts fill their parent and own its
safe-area padding; do not inset them again. Tutorial targets name retained UI
nodes.

## 5. Package lifecycle

`og api` discovers UI resources; `og inspect ui`, `og preview ui` and
`og add ui` measure, preview and copy them; command help owns the options.
Content dependencies, art and licences cook with their declarations. Engine
UI fixes belong in the shared component; an ejected copy belongs to the game.
Packs restyle components without importing game state.

## 6. Acceptance and debugging

Component fixtures provide representative states for `og preview ui` and the
gallery. `og inspect ui` and `og preview ui` cross screens, styles, layouts,
breakpoints, locales and text scales (see command help). Check desktop and
phone layouts, keyboard, pad and touch input, and
non-default states. Text must stay readable over the real scene; motion is
interruptible and respects reduced motion. Missing-art placeholders are not
finished art. Frames are judged for quality, not distance from a reference;
new pack art needs owner sign-off.

The development UI debugger shows the retained tree, warnings, layout and
style provenance. `og inspect ui` reports elements, focus order, overlaps,
drawn text and draw commands. Probe `pickUi` identifies a visible or
interactive element, its rectangle and source rules. Tooling changes runtime
memory, never author source.

`og ui --project DIR` (also `og preview ui --live`) serves an interactive
workbench. `--list --json` discovers exported capitalized TSX functions and
arrow functions without evaluating them; `--builtin` includes engine controls,
screens and components. The workbench copies author inputs into
`.og/ui-workbench`, cooks presentation declarations and their dependencies,
and mounts one component in a dedicated 2D Worker. It never imports the
game entry or starts its game server. Component modules must themselves be
safe to import independently of the game's entry.

`fixtures` exports supply named props. A `mocks` export, either beside the
component or in `Name.ui-mock.ts`, supplies `{ props, device, stores }`;
store keys are `scope/id`. The workbench intercepts world sends and input
intents, logs callbacks, and supplies the selected device's glyphs. Controls
edit props and stores, presentation assets, viewport and safe area, locale,
seeds, text scale and color vision. The inspector reads retained
boxes and classes; live diagnostics use the shared UI checker without GPU
readback. This host uses the engine WebAssembly distribution, not a separate
standalone UI or browser JSX compiler.

Development TSX replacements use stable component proxies. Matching local
signal slots and compatible tree paths retain signal values, focus, input
text, caret and scroll offsets; incompatible structural edits may remount
them. UI-only saves do not reload the game world. Changing simulation or
bootstrap code still uses the ordinary reload path. Publish builds do not
include component replacement. Named store checkpoints remain separate from
development-local signal retention.

## 7. Implementation boundaries

`packages/engine/src/node/build.ts` compiles TSX with the vendored NSH JSX
transform through the native addon; compiled components call the renderer in
[`rt.ts`](../packages/engine/src/ui/rt.ts). The renderer sends ordered OGWire
`UiPatch` batches through `og_engine_ui_patch`, declared in
[`ui_wire.rs`](../crates/og-api/api/ui_wire.rs) (operations, events, material
bindings, checkpoints); `UiPatchReply` carries events and refusals back, and a
refused operation stops its batch after the operations already applied. Mount
builds the tree before its first painted frame; strings are registered before
the first translated read.

The compiler and the retained UI also build as modules of their own, beside
the engine's wasm and never part of it. `@origingame/engine/jsx`
(`crates/og-jsx-wasm`, `packages/engine/scripts/build-jsx.sh`) is the addon's compile with
the addon's OGWire reply, for a browser, a Worker or a bundler plugin.
`@origingame/engine/ui/preview` (`crates/og-ui-preview`,
`packages/engine/scripts/build-ui-preview.sh`) is the retained tree, the text stack and the
paint pass (`crates/og-ui-paint`, which og-render draws in a frame) with no
renderer and no world: it binds as the UI's host, so `mount`
and compiled components run unchanged, answers `og_engine_ui_patch`,
`og_ui_viewport`, `og_ui_layout` and `og.i18n`'s `locale`, `t`, `has` and
formatters, and refuses every other host call by name (world reads, loaded
art). Its page gives it fonts, an optional cooked pack, a bundle manifest
and the cooked string tables its components import, the surface, input and
each frame's time; it draws on a hardware WebGPU canvas and, without one, still lays
out, takes input and fires events. Every host makes its class resolver in
`og_ui_next::resolver`, keeps its localization in `og_i18n::Localization`,
and makes its viewport, layout and localization answers in
`og_ui_next::wire`.

Stores and TSX share [`signals.ts`](../packages/engine/src/ui/signals.ts):
values, memos and subscriber lifetimes stay in TypeScript, and source values
enter Rust only as an opaque checkpoint beside world snapshots. Restore
updates sources in one signals batch and recomputes derived values before
subscribers run. Rust owns the retained tree, not a binding evaluator or a
second store graph.

`og-ui-next` owners: `arena` (flat node storage), `classes` and `record`
(utility resolution to typed records), `tree/` (mutation, layout, input,
paint preparation), `text` (`og-text` integration), `motion/`, `a11y` (data
for host mirrors and adapters), `layout` (`file.layout`, breakpoint rules,
HUD docking), `pack/` and `theme` (style layers and theme values). Class
strings are cached by the active pack; there is no per-element
cascade. `data-*` variants test presence; `data-[state=open]:` and
`group-data-[state=open]/name:` test attribute equality.
Layout, focus, gestures, scrolling and UI motion are presentation state.

Packs, themes and layouts cook to native binary values
(`og.UiPack`, `og.UiLayout`) under their canonical content IDs; theme
dimensions are in [templates/themes/dimensions](../templates/themes/dimensions/README.md).
Generated pack JSON is never hand-edited.
