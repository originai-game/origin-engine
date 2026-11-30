# Built-in screens

Screen modules are TSX components under this directory. Their exported props,
callbacks, locale tables and `fixtures` are the current catalogue; discover
built-ins with `og api find`. [UI](../../../../../docs/ui.md) owns composition,
styling and lifecycle.

Mount a screen with `mount(world, Component, props, { layer: "menu" })` and call
the returned disposer to close it. The game owns pause and navigation state;
screen metadata does not execute gameplay. Optional action callbacks determine
which actions a screen offers; check its source for disabled/pending behavior.

Full-screen layouts fill their parent and own safe-area padding. Do not apply
the same inset twice. Tutorial targets name retained UI nodes, not DOM IDs.
Packs restyle named slots; change private layout by ejecting, not selectors.

`og add screen pause --builtin screens/pause` copies TSX and locale tables into
the game and wires the project-owned screen. Preview fixtures from repository root with
`bun packages/engine/src/node/gallery.ts --only screens/`.
