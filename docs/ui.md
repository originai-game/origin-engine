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
Games style their UI directly with Tailwind utility classes, design tokens from
`packages/design/tokens/*.css`, built-in curated game fonts (`font-sans`,
`font-display`, `font-serif`, `font-title`, `font-mono`, `font-rounded`),
shared game icons and input device glyphs (`templates/styles/shared/`),
GPU SDF corners, live 3D `backdrop-blur-*`, and direct nine-slice / three-slice
frames via `<View frame={{ ... }} />`. There is no separate UI theme, style-kit,
pack-slot, or layout-preset layer; each game owns its visual direction directly
in TSX and content assets.

### 3.3 Built-in UI assets

`packages/design/tokens/*.css` generates the default token table and pack blob
([design package](../packages/design/README.md)). The cook automatically bundles
the 6 built-in game fonts, shared icon atlas, input device glyphs, and subtle UI
SFX from `templates/styles/shared/` (plus CJK fallback fonts when needed). A game
supplies any custom portraits, icons, key art, or nine-slice frames from its own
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

Built-ins are found with `og api find` and imported directly from
`@origingame/engine/ui` or `@origingame/engine/ui/controls` (or authored as
project-owned code in `src/ui/` and `src/screens.tsx`). Full-screen layouts own their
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
