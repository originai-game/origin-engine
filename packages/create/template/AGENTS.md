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
- `og api list --kind <kind>` enumerates; kinds are `module`, `file`, `component`, `behavior`, `screen`, `control`, `layout`, `system`, `genre`, `kit`, `look`, `theme`, `sfx`, `vfx` and `font`.
- `og api show creation` and `og api show commands`.

## Commands

- `og --help`, then `og <command> --help`.
- Author with `og add`, `og set`, `og mv` and `og rm`. Add kinds are `content`, `asset`, `source`, `test`, `server`, `scene`, `prefab`, `look`, `style`, `strings`, `font`, `sfx`, `vfx`, `ui`, `screen`, `hud`, `layout`, `system` and `kit`.
- `og dev` or `og dev --web`, `og check`, `og test`, `og run --headless --commands "..."`, `og build`.

## Rules

- `og check` reports UI misuse as errors (OG91xx); each names what to use instead. Fix them all.
- Use the built-in UI components and the default UI pack first. A look is optional; genre never implies one.
- For a component the built-ins lack, compose `og.ui` behaviors with `definePrimitive`; never hand-write focus, gamepad navigation, selection or drag.
- Simulation is deterministic: use the engine's seeded randomness and tick time, never `Math.random()` or the wall clock.
