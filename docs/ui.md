# Game UI contract

The engine UI is retained TSX drawn by `og-ui`; in the browser it stays in
the Worker. Props and operations live in
[`src/ui/types.ts`](../packages/engine/src/ui/types.ts) and `og api show`.

## 1. Scope and ownership

The engine owns elements, layout, text, input, focus and accessibility and the
built-in components; packs, themes and layouts own visual treatment; games own
content and the consequences of UI intents. UI is outside the simulation hash:
it reports intents through `og.input.intent` and never decides an outcome.

## 2. Composition contract

### 2.1 Retained authoring model

- A component function runs once: read reactive props in JSX or accessors.
- Register UI in `og.game`'s `ui(world)`, not per tick.
- Built-in components draw what the game tells them; every figure, verdict
  and decision comes from the game. Value-changing components are controlled:
  without their callback they are read-only.
- A hold-to-confirm control never skips its duration.
- Ground marks (rings, telegraphs, paths) are `og.Decal` and
  `og.render.lines`, not UI. Layout reads never feed back into simulation.
- Use checked locale tables with `t`, never concatenated fragments.
- A store write that changes nothing notifies no one, and `useStore` follows an
  object's fields apart: a system may publish its whole view model every tick.

### 2.2 Responsive layout system

Spatial topology stays out of component TSX and skins: use safe-area and HUD
utilities, breakpoints, container queries, density steps and `file.layout`.
`og check` reports oversized fixed container lengths (`>= 160px` / scale `>= 40`
/ `>= 10rem` on `w-`, `h-`, `min-w-`, `min-h-`, `size-`, `basis-` and matching
constant inline styles) as OG9119; use named steps for container dimensions,
while fine decorative geometry (`h-px`, `w-px`, offsets, spacing, `max-w-*`,
`max-h-*`, trim and pixel-grid multiples) stays free.
No built-in screen draws an action button or a Back button: a menu's entries
are type, rows act on confirm, and every other action is a footer hint.

## 3. Style contract

### 3.1 Tokens and literal values

Built-in components use named theme steps and roles for container sizing, while
fine decorative geometry (`h-px`, `w-px`, small trims, offsets, `max-w-*`,
`max-h-*` and pixel-grid integer multiples) may be authored directly.
`og check` rejects unknown utilities, unrendered inline styles, oversized fixed
container lengths (`>= 160px` / scale `>= 40` / `>= 10rem`, OG9119) and
impossible variants (OG91xx errors). A slot that paints a ground owns its ink;
text over the scene is stage type (`Type.stage`: stroked, in the stage inks and
on a dark scrim where it needs one, whatever the palette's tone), never a slab;
an art frame gets no second border.

### 3.2 Packs and palettes

`project.ts`'s `ui` names pack, layout and seeds, independent of the look at
runtime (`og.render.applyLook` never mutates the UI). At project creation, each
look preset in `packages/knowledge/looks/catalogue.json` declares a default
`uiStyle` and `uiTone` pairing that `og create` writes into `project.ts`
(`ui.pack` and `ui.seeds`), and callers may override it with `--ui <slug>` (or
`--ui default`) or by editing `project.ts`. UI drawn over the scene uses the
stage roles.

The engine ships eight art-directed UI Style Kits under `templates/styles/`
(`@styles/dark-fantasy`, `@styles/scifi-holo`, `@styles/anime-slash`,
`@styles/pixel-crisp`, `@styles/wuxia-ink`, `@styles/cozy-wood`,
`@styles/arcade-pop`, `@styles/tactical-clean`) alongside the neutral default
pack. Each kit combines multi-layer raster surface art (9-slice frames, button
plates, meter casings, inventory slots, ornamental dividers and tileable
background textures) with tuned palette seeds, typography, shape and motion
tokens. Games may also write their own `file.theme` recipe in `content/styles/`
(`og add style <name> --value <json>`) using token dimensions
(`templates/themes/dimensions/`, `og api list --kind dimension`) and a pack
patch whose `variants` restyle slots.

The default pack's slots are composed from a surface grammar: `Surface.*`
(window, band, strip, plate, well, slot, rim, face, key, track, fill, row, tag,
rule, mark, scrim) and `Type.*` (title, kicker, label, figure, stage). Every
other slot names them with `@Surface.…` and adds only its own layout. A recipe
picks a `shape` (which sets `theme.radius` and propagates its corner SDF onto
`Surface.*`) and an optional `surface` preset (`glass`, `lipped`, `wood`,
`brushed`, `ink`, `neon`, `pixel`) that dresses the grammar and depth tokens,
then refines any slot in `pack.variants` or `pack.theme`. A built-in window is
a band, an optional strip, a body and a foot (`Panel`).

### 3.3 Pack assets

`packages/design/tokens/*.css` generates the default pack
([design package](../packages/design/README.md)). Shipped Style Kits carry
their own raster art under `templates/styles/<slug>/art/` (`panel-frame`,
`button-frame`, `bar-frame`, `slot-frame`, `ornament-divider`, `surface-tex`),
exposed through `@styles/<slug>` and cooked with the bundle. A game recipe
supplies any additional resources its components' slots name from the game's
own content.

### 3.4 Font packs

Adding one font must not change another font's cooked output. Keep the
pack's licence files.

Each face ships a subset for the game's locales together: reached UI and
code literals, messages, data-table and dialogue strings, and captions.
The subset keeps shaping alternates, composite outlines, variations and the
pixel grid. Dynamic numbers and labels have printable ASCII, Latin-1,
general, CJK and fullwidth punctuation, and common Chinese numerals.
To cover additional runtime input (for example a list of player names),
put its alphabet in a game string. The runtime tries the cooked fallback
faces; it never downloads a system font. For an uncovered printable glyph
it paints a diamond and logs the character and code point. Word segmentation is independent of
glyph coverage: the locale keeps its ICU dictionary so dynamic input
has the same word boundaries as authored text.

## 4. Shipped catalogue

Built-ins are found with `og api find`; `og add ui` and `og add screen` copy
them into the game as project-owned code. Full-screen layouts own their
safe-area padding; do not inset them again.

A built-in is in the catalogue because many kinds of game need what it does,
or because it holds behaviour that is hard to get right: input and focus, world
anchoring, timing, layout arithmetic. One built-in answers one function, and it
is named and filed for that function (`base`, `hud`, `world`, `panels`, `card`,
`flow`, `system`, `layout`, and `controls`), never for a genre. The catalogue holds no genre
copy of a generic component and no whole HUD of one genre. Each engine service
(purchases, achievements, the player, friends and invites, the leaderboards)
and each loop live games share (mail, the pass, daily rewards and quests, news,
chat) has its panel; it draws what the game passes and names no host, so the
same panel serves a game on a platform and one shipped alone. A generic
component draws from the numbers alone and words its own labels; the game
overrides what it wants.
A genre's `og api` page names the built-ins its screens usually show.

## 5. Package lifecycle

Engine UI fixes belong in the shared component; an ejected copy belongs to
the game. Packs never import game state.

## 6. Acceptance and debugging

Check desktop and phone, keyboard, pad and touch, and non-default states with
`og inspect ui` and `og preview ui`. Text stays readable over the real scene;
motion is interruptible and respects reduced motion. Placeholders are not
finished art; frames are judged for quality; new pack art needs owner
sign-off. UI tooling changes memory, never author source.

## 7. Implementation boundaries

Tree operations cross as OGWire `UiPatch`
([`ui_wire.rs`](../crates/og-api/api/ui_wire.rs)). Signals stay in TypeScript
([`signals.ts`](../packages/engine/src/ui/signals.ts)); Rust owns the retained
tree. `@origingame/engine/jsx` (`packages/engine/scripts/build-jsx.sh`) and
`@origingame/engine/ui/preview` (`packages/engine/scripts/build-ui-preview.sh`)
build beside the engine's wasm, never in it. Generated pack JSON is never
hand-edited.
