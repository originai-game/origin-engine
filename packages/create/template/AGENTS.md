# Origin Engine game project

Everything you edit is TypeScript; never write Rust.

## Layout

- `project.ts`: the project's configuration (`defineProject`); `og-project.json` pins the engine.
- `content/**/*.ts`: one `file.<type>({...})` declaration per file; `content/a/b.ts` is `ref("base/a/b")`.
- `assets/`: raw files, cooked only when a `content/` file declares them.
- `src/main.ts` is the entry; UI is TSX. `tests/*.og.ts` are playtests.
- `.og/`, `cooked/`, `og-out/`, `dist/` are generated; do not edit them.

## Menu art and audio

The menus read optional slots: key art `content/ui/key-art.ts` (16:9, 1920x1080), logo `content/ui/logo.ts` (transparent) and menu music `content/audio/menu-music.ts` (a seamless loop). Replace a file to replace it; no code is needed.

## Screens

`src/shell-state.ts` keeps the screens as a stack; open one with `sendShell(world, "show", name)`.

## Finding the API

Look things up instead of guessing:

- `og api find <words>` searches; `og api show <name>` shows one entry, e.g. `og api show physics` or `og api show file:terrain`.
- `og api show <genre> --kind genre` lists what a genre's games usually need, with the API entries and UI components that answer each. The game's genre is in `project.ts`'s `create` block. It is a catalogue to choose from: nothing in it is installed, and the game decides its rules.
- `og api list --kind <kind>` enumerates; kinds are `module`, `file`, `component`, `behavior`, `ui`, `screen`, `control`, `layout`, `system`, `genre`, `look`, `theme`, `dimension`, `sfx`, `vfx` and `font`.
- `og api show creation` and `og api show commands`.

## UI

- Components: `og api find <what the player should see>` (a health bar, a kill feed), or the genre page's list. `og api show <Name>` gives a component's props and what each shows; `og add ui <name>...` copies them into `src/ui/` to change them.
- A component reads the world itself: `og api show useRecord`; `og api list --kind ui` lists the hooks and elements a component is built from. Project into a store only what no record holds.
- Look: a new game is drawn in the engine's default pack. `project.ts` `ui.seeds` states its colours. For more, write the game's own recipe: a `file.theme` in `content/styles/` stating its colours and one value per dimension (`og api show file:theme`, `og api list --kind dimension`), named by `ui.pack` (`og add style <name> --value <json> --activate` writes both).
- See it: `og preview ui` renders the screens, `og inspect ui` measures them, `og ui` opens the workbench.

## Commands

- `og --help`, then `og <command> --help`.
- Author with `og add`, `og set`, `og mv` and `og rm`. Add kinds are `content`, `asset`, `source`, `test`, `server`, `scene`, `prefab`, `look`, `style`, `strings`, `font`, `sfx`, `vfx`, `ui`, `screen`, `hud`, `layout` and `system`.
- `og dev` or `og dev --web`, `og check`, `og test`, `og run --headless --commands "..."`, `og build`.

## Rules

- `og check` reports UI misuse as errors (OG91xx); each names what to use instead. Fix them all.
- Use the built-in UI components and the default UI pack first. A look is optional; genre never implies one.
- For a component the built-ins lack, compose `og.ui` behaviors with `definePrimitive`; never hand-write focus, gamepad navigation, selection or drag.
- Simulation is deterministic: use the engine's seeded randomness and tick time, never `Math.random()` or the wall clock.
