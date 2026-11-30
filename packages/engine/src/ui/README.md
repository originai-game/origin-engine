# Built-in UI library

Retained TSX UI shared by native and web hosts. [The UI contract](../../../../docs/ui.md)
owns composition, styling, lifecycle and acceptance; [implementation boundaries](../../../../crates/og-ui-next/CONVENTIONS.md)
locate the Rust/TS bridge.

- `controls/`: interactive primitives.
- [components/](components/README.md): HUD, world labels and data/presentation pieces.
- [screens/](screens/README.md): full-screen composition and feedback.
- `rt.ts`, `types.ts`: renderer and host props/events.

Props, exported fixtures and locale tables live beside each TSX implementation.
Command help for `og inspect ui`, `og preview ui` and `og add ui` describes
measurement, preview and project-owned copies. The generated API reference is
queried through `og api find` and `og api show`; no separate guide is shipped.
