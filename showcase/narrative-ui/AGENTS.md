# The Archivist's Study (`showcase/narrative-ui`)

Interactive narrative and rich reactive UI showcase built with Origin Engine's modern API:

- **Flow-driven storytelling**: `og.flow.load` + `og.flow.start` runs directly in `GameDesc.start` (zero tick-boundary hacks) across 3D camera segments over a warm indoor sanctum backdrop.
- **State boundary**: Simulation clues, rapport, and artifacts are read via `useResource(Investigation)` and `useRead` (0-FFI on idle ticks); `useStore` holds strictly UI session state (journal drawer open, active tab, selected entry).
- **Rich `<Scroll>` UI & tokens**: Layered `bg-layer-1`..`bg-layer-3`, `border-border`, `text-fg`, `text-fg-muted`, `text-primary` tokens with `<Tabs>`, `<Scroll>`, and `<Conversation>`.
- **Live i18n & RTL**: Instant switching between English (`en`), Arabic (`ar`, `direction: "rtl"`), and Simplified Chinese (`zh-CN`).
- **Playtests**: `og test .` runs `tests/narrative.og.ts`.
