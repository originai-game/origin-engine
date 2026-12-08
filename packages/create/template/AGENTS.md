# Origin Engine game project

Everything you edit is TypeScript; never write Rust.

## Layout & API

- `project.ts` (`defineProject`), `og-project.json` (engine pin), `content/**/*.ts` (`file.<type>`, referenced via `ref("base/...")`), `assets/`, `src/main.ts`, `tests/*.og.ts`. Never edit `.og/`, `cooked/`, `og-out/`, `dist/`.
- Look up APIs via `og api find <words>`, `og api show <name>` (e.g. `og api show physics`, `og api show file:terrain`, `og api show useRecord`), `og api show <genre> --kind genre`, and `og api list --kind <kind>`.

## UI & State

- **UI imports**: `@origingame/engine/ui` (9 host primitives `View`, `Text`, `Image`, `Icon`, `Scroll`, `Line`, `Path`, `Effect`, `Input`, plus `useTexture`, `mount`, signals, hooks, behaviors) and `@origingame/engine/ui/controls` (`SafeFrame`, `Pressable`, `Button`, `InputGlyph`, `Slider`, `Switch`, `Checkbox`, `Tabs`/`Tab`, `Select`, `MenuList`/`MenuEntry`, `Dialog`, `Tooltip`, `Progress`, `TextField`/`TextArea`, `RichText`, `Viewport3D`, `WorldAnchor`, `defineScreenStack`).
- **State boundary**: read simulation state directly via `useRecord("player", og.Health)` / `useResource(Score)` (O(1) 0-FFI on idle ticks); keep `useStore` strictly for UI session state (`StateScope::Session`).
- **Styling**: compose bespoke game UI directly with Tailwind classes, game fonts (`font-display`, `font-serif`, `font-sans`, `font-pixel`, `font-mono`), GPU SDF corners (`corner-cut-*`, `corner-notch-*`, `corner-pixel-*`), frosted 3D glass (`backdrop-blur-*`), and direct `<View frame={{ src, slice, width, fill, contentInset, fillInset }} />` nine-slice artwork.
- Optional screen routes register in `src/screens.tsx` via `og add screen <name>` and open with `showScreen(world, name)`.

## Commands & Rules

- `og check`, `og test`, `og dev`, `og run --headless --commands "..."`, `og build`, `og preview ui`, `og inspect ui`; author with `og add`/`set`/`mv`/`rm`.
- Fix every `OG91xx` error. Compose custom widgets with `definePrimitive` + behaviors. Keep simulation deterministic (`og.rng`, `og.Time`; never `Math.random()` or wall clock).
