# Origin Engine game project

Everything you edit is TypeScript; never write Rust.

## Layout & API

- `project.ts` (`defineProject`), `og-project.json` (engine pin), `content/**/*.ts` (`file.<type>`, referenced via `ref("base/...")`), `assets/`, `src/main.ts`, `tests/*.og.ts`. Never edit `.og/`, `cooked/`, `og-out/`, `dist/`.
- Look up APIs via `og api find <words>`, `og api show <name>` (e.g. `og api show physics`, `og api show file:terrain`, `og api show useRecord`), `og api show <genre> --kind genre`, and `og api list --kind <kind>`.

## UI & State

- **Tiered imports**: `@origingame/engine/ui` (core primitives, signals, hooks, behaviors), `@origingame/engine/ui/controls` (controls & layout), `@origingame/engine/ui/game` (cross-genre HUD/world/panels). Genre recipes (`LapHud`, `SkillTreePanel`, `FlowShell`, …) copy via `og add ui <recipe>`.
- **State boundary**: read simulation state directly via `useRecord("player", og.Health)` / `useResource(Score)` (O(1) 0-FFI on idle ticks); keep `useStore` strictly for UI session state (`StateScope::Session`).
- **Tokens**: use `bg`, `bg-subtle`, `layer-1`..`layer-4`, `hover`, `pressed`, and semantic roles; customize colours in `project.ts` `ui.seeds` or `file.theme`.
- Optional menu slots: `content/ui/key-art.ts`, `content/ui/logo.ts`, `content/audio/menu-music.ts`. Open routes with `sendShell(world, ShellCmd.Show, name)`.

## Commands & Rules

- `og check`, `og test`, `og dev`, `og run --headless --commands "..."`, `og build`, `og preview ui`, `og inspect ui`; author with `og add`/`set`/`mv`/`rm`.
- Fix every `OG91xx` error. Compose custom widgets with `definePrimitive` + behaviors. Keep simulation deterministic (`og.rng`, `og.Time`; never `Math.random()` or wall clock).
