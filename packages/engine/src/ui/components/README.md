# Built-in components

TSX presentation pieces, exported by [`index.tsx`](index.tsx). Import from
`@origingame/engine/ui/components` or its functional subpath. Source interfaces
own props, callbacks, pack slots and fixtures; [UI](../../../../../docs/ui.md)
owns the shared contract rather than duplicating signatures here.

- `base/`: small reusable blocks.
- `hud/`: controls and readouts over play.
- `world/`: entity-anchored labels, maps and compass.
- `panels/`: inventories, quests, conversation and data views.
- `meta/`: shop, social, rewards and progression presentation.
- Genre directories group specialized presentation, never gameplay rules.

Components display supplied state and report intents. Games own costs, legality,
rewards and outcomes. Exported `fixtures` provide named states for the gallery:
`bun packages/engine/src/node/gallery.ts --only hud/` from repository root.
Visual acceptance requires inspecting the relevant schemes, sizes and states.

`og ui eject hud/stat-bar` copies that component and locale tables and rewrites
matching game imports, not engine-internal imports. New imports name the copy.
Use command help for paths and overwrite options.
