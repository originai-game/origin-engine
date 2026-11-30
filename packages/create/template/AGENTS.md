# Origin Engine game project

Everything you edit is TypeScript. The engine is a prebuilt binary; never
write Rust.

## Layout

- `og-project.json`: the project marker, containing only the concrete engine version.
- `project.ts`: project configuration, `export default defineProject({...})`, including the required name and optional look/UI. A look reference such as `base/looks/<id>` is declared in `content/looks/<id>.ts`.
- `content/**/*.ts`: one asset declaration per file,
  `export default file.<type>({...})` from `@origingame/engine/author`.
  `content/a/b.ts` has the ID `base/a/b`; refer to it with `ref("base/a/b")`.
- `assets/`: raw files (images, models, audio, fonts). A raw file is cooked
  only when a `content/` file declares it with `file.import`.
- `src/`: game code; `src/main.ts` is the entry, UI is TSX.
- `tests/*.og.ts`: playtests.
- `.og/`, `cooked/`, `og-out/`, `dist/` are generated; do not edit them.

## Menu art

The title, main menu, loading and credits screens read two art slots at start:

- key art: `content/ui/key-art.ts` = `file.import({ kind: "texture", source: "assets/ui/key-art.png" })`, 16:9 at 1920x1080 (9:16 for a phone game); brief kind `keyArt`.
- logo: `content/ui/logo.ts` = `file.import({ kind: "texture", source: "assets/ui/logo.png" })`, transparent, about 1200x500; brief kind `logo`.

Replace an image by replacing its file. With no declaration the screens use the UI pack's backdrop and set the game's name as its wordmark; no code is needed either way.

## Finding the API

Look things up when you need them instead of guessing:

- `og api find <words>`: search the API, file types and UI components.
- `og api show <name>`: one entry, e.g. `og api show og.physics`,
  `og api show file:terrain`, or a component name.
- `og api list --kind module|file|component`: everything of one kind.
- The types in `@origingame/engine` are the source of truth; `og check`
  reports what is wrong.

## Commands

- `og add content <module/id> <kind> --value '<json>'`: add a checked declaration.
- `og add source src/path.ts --from <file|->`: add game code (stdin with `-`); `--force` replaces an existing source/test file.
- `og add test tests/name.og.ts`: add a startup playtest; `--from` supplies your own.
- `og add screen <name>`: add a menu-layer route to `src/shell-routes.tsx` and its capture script to `project.ts`. `shell_show:<name>` opens a screen through the shell's intent path.
- `og add kit <name>`: install editable gameplay, checked content, a HUD and a smoke playtest; `og api list --kind kit` lists supported forms.
- `og set <scene> <entity> <component> <field> '<json>'`: edit its source literal; computed values report their location without writing. `og set <content-id|project> <pointer> '<json>'` edits declaration or project configuration literals. All four accept `--json`.
- `og dev` (native) or `og dev --web`: run with hot reload.
- `og check`: type-check game code and declarations.
- `og test`: run tests and playtests.
- `og run --headless --commands "..."`: scripted run with screenshots and dumps.
- `og build`: export the web build to `dist/`.

Dev, run, test and build cook assets themselves.

## Rules

- Fix UI warnings from `og check` (OG91xx) to zero; each names the token to use instead.
- Use the built-in UI components and the engine's default UI pack before writing your own UI. A look is optional: without one the engine renders realistically, with no stylised art contract. Genre never implies a look. Only apply a stylised look when the game asks for that style.
- For a component the built-ins lack (a drag grid, a radial menu, a skill tree), compose it from `og.ui` behaviors with `definePrimitive` (`og api find behavior`); do not eject a component or hand-write focus, gamepad navigation, selection or drag.
- Simulation is deterministic: use the engine's seeded randomness and tick
  time, never `Math.random()` or the wall clock in game logic.
