# Origin Engine game project

Edit TypeScript only; never write Rust or touch `.og/`, `cooked/`, `og-out/`, `dist/`.

## Layout & Discovery

- `project.ts` (`defineProject`), `og-project.json`, `content/**/*.ts` (`file.<type>`, referenced via `ref("base/...")`), `assets/`, `src/main.ts`, `src/screens.tsx` (optional routes via `showScreen`), `src/skin.ts` (what every UI piece looks like; the screens hold content and places), `tests/*.og.ts`.
- Look up APIs via `og api find <words>`, `og api show <name>` (e.g. `og api show physics`, `og api show file:terrain`, `og api show useRecord`), `og api show <genre> --kind genre`, and `og api list --kind <kind>`.

## Commands

- Verify & run: `og check`, `og test`, `og dev`, `og run --headless --commands "..."`, `og probe`, `og build`, `og preview ui`, `og inspect ui`, `og game`, `og eval`, `og experiment`, `og schema`.
- Author atomically with `og apply`/`set`/`mv`/`rm`.
- Keep simulation deterministic (`og.rng`, `og.Time`); read sim state in UI via `useRecord` / `useResource` and keep `useStore` for UI session state.

## Effects

Every hit, ability and ultimate the player sees has an effect made for this game, in `content/fx/`. `og api show file:vfx` gives the steps in full; read it before writing one.

1. Draw it first: `og brief effect "<what is seen at this beat>" --reference <screenshot of the game>` prints the prompt for each beat's picture.
2. Build it as a `file.vfx`, the main shape before anything else, and play it with `og.vfx.spawn`.
3. Set it beside its pictures with `og preview vfx <id> --keys <folder>` and change what differs, until each beat reads as its picture does.
