# Game UI contract

The engine UI is retained TSX drawn by `og-ui-next`; in the browser it stays in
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
`og check` reports raw numeric lengths (OG9119); use named steps.
No built-in screen draws an action button or a Back button: a menu's entries
are type, rows act on confirm, and every other action is a footer hint.

## 3. Style contract

### 3.1 Tokens and literal values

Built-in components use named theme steps and roles, never raw lengths.
`og check` rejects unknown utilities, inline styles and impossible variants
(OG91xx errors). A slot that paints a ground owns its ink; text over the scene
needs a plate; an art frame gets no second border.

### 3.2 Packs and palettes

`project.ts`'s `ui` names pack, layout and seeds, independent of the look; a
look never changes the UI. UI drawn over the scene uses the stage roles.

Every game starts in the default pack. Its `ui.pack` is a recipe of its own
(`file.theme`): the palette's colours, one value per dimension
(`templates/themes/dimensions/`, `og api list --kind dimension`) and a pack
patch. The recipes in `templates/themes/` are examples, never a selection:
creation offers none and no ID names one; `og add style <name> --from
<recipe>` copies one into the project.

### 3.3 Pack assets

`packages/design/tokens/*.css` generates the default pack
([design package](../packages/design/README.md)). Each example recipe supplies
the resources its components' slots name.

### 3.4 Font packs

Adding one font must not change another font's cooked output. Keep the
pack's licence files.

## 4. Shipped catalogue

Built-ins are found with `og api find`; `og add ui` and `og add screen` copy
them into the game as project-owned code. Full-screen layouts own their
safe-area padding; do not inset them again.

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
