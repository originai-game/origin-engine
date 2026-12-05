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

Replace an image by replacing its file. With no key art the title, main menu and credits stand on the running scene (the world runs behind them; gameplay systems are bound to the `session` state's `playing`), and the loading screen on the UI pack's backdrop; with no logo the game's name is set as the pack's wordmark. No code is needed either way.

## Menu audio

The shell plays one audio slot it loads at start:

- menu music: `content/audio/menu-music.ts` = `file.import({ kind: "sound", source: "assets/audio/menu-music.ogg" })`, a seamless loop; it plays on the music bus at the title and the main menu and fades out into play.

With no declaration the menus have only the UI pack's interaction sounds. A paused game's music and effects drop and muffle behind the pause menu; the settings screen has master, music and effects volumes.

## Screens

`src/shell-state.ts` keeps the game's screens as a stack (`screens`, a `defineScreenStack`): the `session` state is the screen shown, and `screenRules` says what holds on each (the world's clock, the input maps, the music slot, the paused mix, the pointer lock); a screen with no rule of its own takes them from the screen it opened over. Open a screen with `sendShell(world, "show", name)`; Back closes it. In play a pad's Start or Escape pauses; the Pause button is shown to touch alone. A screen has no Back button: Back is a pressable hint in its footer.

## Finding the API

Look things up when you need them instead of guessing:

- `og api find <words>`: search the API, file types and UI components.
- `og api show <name>`: one entry, e.g. `og api show physics`,
  `og api show file:terrain`, or a component name.
- `og api list --kind <kind>`: enumerate modules, file types, components, behaviors and built-in catalogues; use kinds `module`, `file`, `component`, `behavior`, `screen`, `control`, `layout`, `system`, `kit`, `look`, `theme`, `sfx`, `vfx` or `font`. `og api find <words> --kind <kind>` narrows a search.
- `og api show creation` and `og api show commands`: creation choices and the timed-command vocabulary.
- The types in `@origingame/engine` are the source of truth; `og check`
  reports what is wrong.

## Commands

- Start with `og --help`, then `og <command> --help` for the current options; use `og api` for types and built-ins, not guessed signatures.
- Author with `og add`, `og set`, `og mv` and `og rm`: checked, transactional source/configuration edits. Add kinds are `content`, `asset`, `source`, `test`, `server`, `scene`, `prefab`, `look`, `style`, `strings`, `font`, `sfx`, `vfx`, `ui`, `screen`, `hud`, `layout`, `system` and `kit`.
- `og add screen <name>` registers a shell route and capture script; `shell_show:<name>` opens it. `og add hud <name>` creates HUD source. `og add layout <preset>` and `og add system <name>` copy editable compositions or mechanisms; `og add kit <name>` installs project-owned gameplay. Query the corresponding `og api list --kind <kind>` before choosing a built-in.
- Use `og brief` for project-aware creation briefs, `og inspect` for project/asset/runtime facts and `og preview` for visual output. `og inspect ui` and `og preview ui` cover screen/style/layout/breakpoint/locale/text-scale matrices.
- Run `og dev` (native) or `og dev --web` for hot reload, `og check` for static validation, `og test` for playtests and `og run --headless --commands "..."` for scripted screenshots/dumps. `og session` manages project-local resident runs; `og probe` inspects a running game, and `og doctor` checks host capabilities.
- Use `og process`, `og bake` and `og export` for asset processing; `og build` exports the web game to `dist/`, and `og serve` runs its backend.

Dev, run, test and build cook assets themselves.

## Rules

- `og check` reports UI misuse as errors (OG91xx); each names what to use instead. Fix them all.
- Use the built-in UI components and the engine's default UI pack before writing your own UI. A look is optional: without one the engine renders realistically, with no stylised art contract. Genre never implies a look. Only apply a stylised look when the game asks for that style.
- For a component the built-ins lack (a drag grid, a radial menu, a skill tree), compose it from `og.ui` behaviors with `definePrimitive` (`og api find behavior`); do not eject a component or hand-write focus, gamepad navigation, selection or drag.
- Simulation is deterministic: use the engine's seeded randomness and tick
  time, never `Math.random()` or the wall clock in game logic.
