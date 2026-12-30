# Origin Engine game project

Edit TypeScript only; never write Rust or touch `.og/`, `cooked/`, `og-out/`, `dist/`.

## Layout & Discovery

- `project.ts` (`defineProject`), `og-project.json`, `content/**/*.ts` (each default-exports one `file.<type>({...})` call, referenced via `ref("base/...")`), `lib/` (what content files share: they import from here and `src/schema/` alone), `assets/`, `src/main.ts`, `src/screens.tsx` (optional routes via `showScreen`), `src/skin.ts` (what every UI piece looks like; the screens hold content and places), `tests/*.og.ts`.
- Look up APIs via `og api find <words>`, `og api show <name>` (e.g. `og api show physics`, `og api show file:terrain`, `og api show useRecord`), `og api show <genre> --kind genre`, and `og api list --kind <kind>`.

## Scenes

Design each place before writing the first of its models: what the picture shows is what gets built.

1. Draw it as the player will see it: `og brief scene "<the place, the hour, who is there and what they do>"` writes the request for an image model. Keep the picture in `design/`. Without an image model, write in `design/<scene>.md` what each line of the request would show there.
2. Write under it a list of everything the picture shows, near to far, the small and the worn things too, and beside each the entry that draws it. The same command prints what such a picture may hold, with its entries: go down it for what this place has too, and read each entry you take before writing it (`og api show <entry>`).
3. Build it from the ground up: land and water, what is built, what grows, who is there, then weather, light and air. Give each surface its own material.
4. Take a frame from the same place and set it beside the design: `og inspect scene <frame>.png --design design/<scene>.png` (without `--design` for one in words). It also lists, from the code, which entries the game uses and which it does not. Build what the design shows and the frame does not, and look again until they agree.

## Interface

Design the HUD and the menus before writing the first of them; `src/skin.ts` starts as a stand-in that looks the same in every new game. The steps are in `og api show Skin`, for ornate and for minimal styles:

1. Capture a frame of play and have the whole screen drawn over it: `og brief uiScreen` writes the request for an image model. Keep one design a screen, in `design/`, named in the skin's `designs`.
2. Make its pieces: painted (`og brief uiPart`, `og process cut`), built without an image model (`og api show file:ui-part`), or flat, from classes.
3. Measure where content goes (`og inspect openings`), write the parts in `src/skin.ts`, and change them until the screen agrees with its design: `og preview ui --screen playing` lays one over the other in `compare-playing.png`. `og inspect ui` names the parts still in the engine's plain look.

## Commands

- See what you made by playing it: `og play "ui:activate:#start;go:<entity>;screenshot:there.png"`. The game opens once and stays open, its clock standing between calls, so look at what came back and then say the next steps. Say where to go, not which keys to hold for how long: `go` in `src/main.ts` names who goes and with which action, so write it with the player and its controls; `play` beside it holds the game's own ways to play, such as a fight, or any move of a 2D game, which has no `go`. `og play help` lists the steps; after a change, `og play quit` first, so the next call opens the game anew.
- Once it plays as it should, keep it: `og play --save tests/<name>.og.ts` writes everything played since the game was opened as a test, `--save <name>.mp4` as a video: both play the steps again and find their way in a game that changed. To compare a look before and after, `--save <name>.input.json` keeps the input itself, and `og play "replay:<name>.input.json;screenshot:after.png"` gives a game just opened the same, tick by tick. `og explore` searches for what nobody thought to play: each thing it finds is a test to copy into `tests/` and a recording, and it prints the `og play "replay:..."` that shows it.
- Verify & run: `og check`, `og test`, `og dev`, `og run --headless --commands "..."`, `og probe`, `og build`, `og preview ui`, `og inspect ui`, `og eval`, `og experiment`, `og schema`.
- Author atomically with `og apply`/`set`/`mv`/`rm`.
- Keep simulation deterministic (`world.resource(og.Rng)`, `og.Time`); read sim state in UI via `useRecord` / `useResource` and keep `useStore` for UI session state.

## Effects

Every hit, ability and ultimate the player sees has an effect made for this game, in `content/fx/`. `og api show file:vfx` gives the steps in full; read it before writing one.

1. Draw it before writing its file: `og brief effect "<what is seen at this beat>" --reference <picture>` prints the prompt for each beat's picture. Any picture of the place or the character will do, so this need not wait for the game to run; until then one `light` stands in for the effect.
2. Build it as a `file.vfx`, the main shape before anything else, and play it with `og.vfx.spawn`.
3. Set it beside its pictures with `og preview vfx <id> --keys <folder>` and change what differs, until each beat reads as its picture does.
