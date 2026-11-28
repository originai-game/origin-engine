# ui-behaviors

A component composed only from `og.ui` behaviors with `definePrimitive`
(`src/ui/loadout.tsx`: `createChange`, `createRovingFocus`), driven by the
keys (Tab, End, Enter), the gamepad (d-pad, A) and the pointer, with the
picked value and the change's `source` read back through the game's facts.
Two runs end on one hash. Its slot classes and pack variants are what
`og check` reads for OG9105 and OG9114.

Read by its `tests/loadout.og.ts`. Inputs: packages/engine/src/ui,
og-ui-next, og-runtime, og-probe. Warm: about 1.2 s.
