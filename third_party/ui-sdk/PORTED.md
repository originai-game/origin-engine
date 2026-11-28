# ui-sdk (vercel-labs/ui)

Apache-2.0 (`LICENSE`). Source: https://github.com/vercel-labs/ui at
`0049e249c84e2157a00e39c9c7ff3f4f7e74240f` (2026-11-28).

`packages/engine/src/ui/behaviors/` ports the design and logic of
`@ui-sdk/core`'s kernel (`definePrimitive`, slots, `createChange`,
controllers) and its foundation behaviors (focus, selection, lists, text
matching, popups, drag and drop, direct manipulation, canvas, shortcuts) to
og.ui. The DOM bindings are not ported: a slot writes og-ui-next host props
and hears the engine's events. Each ported file names its sources in its
header.
