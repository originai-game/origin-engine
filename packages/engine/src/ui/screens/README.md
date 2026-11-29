# Built-in screens

Screen modules are TSX components under this directory. Their exported props,
callbacks, locale tables and `fixtures` are the current catalogue; list copyable
paths with `og ui eject --list`. [UI](../../../../../docs/ui.md) owns composition,
styling and lifecycle.

Mount a screen with `mount(world, Component, props, { layer: "menu" })` and call
the returned disposer to close it. The game owns pause and navigation state;
screen metadata does not execute gameplay. Optional action callbacks determine
which actions a screen offers; check its source for disabled/pending behavior.

Full-screen layouts fill their parent and own safe-area padding. Do not apply
the same inset twice. Tutorial targets name retained UI nodes, not DOM IDs.
Packs restyle named slots; change private layout by ejecting, not selectors.

`og ui eject screens/pause` copies TSX and locale tables and rewrites matching
game imports only. Preview fixtures from repository root with
`bun packages/engine/src/node/gallery.ts --only screens/`.
