# Origin Engine game project

Edit TypeScript only; never write Rust or touch `.og/`, `cooked/`, `og-out/`, `dist/`.

## Layout & Discovery

- `project.ts` (`defineProject`), `og-project.json`, `content/**/*.ts` (`file.<type>`, referenced via `ref("base/...")`), `assets/`, `src/main.ts`, `src/screens.tsx` (optional routes via `showScreen`), `src/skin.ts` (what every UI piece looks like; the screens hold content and places), `tests/*.og.ts`.
- Look up APIs via `og api find <words>`, `og api show <name>` (e.g. `og api show physics`, `og api show file:terrain`, `og api show useRecord`), `og api show <genre> --kind genre`, and `og api list --kind <kind>`.

## Commands

- Verify & run: `og check`, `og test`, `og dev`, `og run --headless --commands "..."`, `og probe`, `og build`, `og preview ui`, `og inspect ui`, `og game`, `og eval`, `og experiment`, `og schema`.
- Author atomically with `og apply`/`set`/`mv`/`rm`.
- Keep simulation deterministic (`og.rng`, `og.Time`); read sim state in UI via `useRecord` / `useResource` and keep `useStore` for UI session state.
