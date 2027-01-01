# Origin Engine game project

Edit TypeScript only; never write Rust or touch `.og/`, `cooked/`, `og-out/`, `dist/`.

## Layout & Discovery

- `project.ts` (`defineProject`), `og-project.json`, `content/**/*.ts` (each default-exports one `file.<type>({...})` call, referenced via `ref("base/...")`), `lib/` (what content files share: they import from here and `src/schema/` alone), `assets/`, `src/main.ts`, `tests/*.og.ts`.
- Look up APIs via `og api find <words>`, `og api show <name>` (e.g. `og api show physics`, `og api show file:terrain`, `og api show useRecord`), `og api show <genre> --kind genre`, and `og api list --kind <kind>`.

## Scenes

Design each place before writing the first of its models: what the picture shows is what gets built.

1. Draw it as the player will see it: `og brief scene "<the place, the hour, who is there and what they do>"` writes the request for an image model. Keep the picture in `design/`. Without an image model, write in `design/<scene>.md` what each line of the request would show there.
2. Write under it a list of everything the picture shows, near to far, the small and the worn things too, and beside each the entry that draws it. The same command prints what such a picture may hold, with its entries: go down it for what this place has too, and read each entry you take before writing it (`og api show <entry>`).
3. Build it from the ground up: land and water, what is built, what grows, who is there, then weather, light and air. Give each surface its own material.
4. Take a frame from the same place and set it beside the design: `og inspect scene <frame>.png --design design/<scene>.png` (without `--design` for one in words). It also lists, from the code, which entries the game uses and which it does not. Build what the design shows and the frame does not, and look again until they agree.

## Interface

The interface is made for this game: one idea from its world, a face or two for its words, and pieces of its own. It starts as a picture, which needs no running game:

```sh
og brief uiScreen "<the idea of this game's interface>: <each element and its words>"
```

It prints the request for an image model, then how the pieces are drawn from the picture, put together and looked at over the running game. A phone's buttons and stick are drawn with it, in a picture of their own: the engine shows none by itself. A line that tells the player what to press names the action, never the key: `"Press <key=jump/> to jump"`, drawn by `<RichText markup={...} />`.

The loading screen is a picture of this game too, and the first thing a player sees. Name that picture and its ground in `project.ts` (`publish: { loading: { image: "assets/ui/<picture>.png", color: "#rrggbb" } }`): they show before any code runs. Then draw the rest over it in one component and give it to `mountLoading(world, Loading)` in `ui`: it covers the game as it opens, as a scene changes and as a level is built (`og.loading.cover`), and the engine puts it up, waits for the whole scene and takes it off. `og api show mountLoading` has one to start from; `og api show loading` says the rest.

What is not seen is the engine's: `defineScreenStack` connects title, play, pause and result, holds the world under a menu and begins a new game; `defineSettings` applies volume, text size, motion and language and keeps them.

## Commands

- See what you made by playing it: `og play "go:<entity>;screenshot:there.png"`. The game opens once and stays open, its clock standing between calls, so look at what came back and then say the next steps. Say where to go, not which keys to hold for how long: `go` in `src/main.ts` names who goes and with which action, so write it with the player and its controls; `play` beside it holds the game's own ways to play, such as a fight, or any move of a 2D game, which has no `go`. `og play help` lists the steps; after a change, `og play quit` first, so the next call opens the game anew.
- Once it plays as it should, keep it: `og play --save tests/<name>.og.ts` writes everything played since the game was opened as a test, `--save <name>.mp4` as a video: both play the steps again and find their way in a game that changed. To compare a look before and after, `--save <name>.input.json` keeps the input itself, and `og play "replay:<name>.input.json;screenshot:after.png"` gives a game just opened the same, tick by tick. `og explore` searches for what nobody thought to play: each thing it finds is a test to copy into `tests/` and a recording, and it prints the `og play "replay:..."` that shows it.
- Verify & run: `og check`, `og test`, `og dev`, `og run --headless --commands "..."`, `og probe`, `og build`, `og preview ui`, `og inspect ui`, `og eval`, `og experiment`, `og schema`.
- Author atomically with `og apply`/`set`/`mv`/`rm`.
- Keep simulation deterministic (`world.resource(og.Rng)`, `og.Time`); read sim state in UI via `useRecord` / `useResource` and keep `useStore` for UI session state.

## Effects

Every hit, ability and ultimate the player sees has an effect made for this game, in `content/fx/`. `og api show file:vfx` gives the steps in full; read it before writing one.

1. Draw it before writing its file: `og brief effect "<what is seen at this beat>" --reference <picture>` prints the prompt for each beat's picture. Any picture of the place or the character will do, so this need not wait for the game to run; until then one `light` stands in for the effect.
2. Build it as a `file.vfx`, the main shape before anything else, and play it with `og.vfx.spawn`.
3. Set it beside its pictures with `og preview vfx <id> --keys <folder>` and change what differs, until each beat reads as its picture does.
