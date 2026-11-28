<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createShortcuts"></a>
### `createShortcuts`

Shortcuts where the focus is (ui-sdk's `createShortcuts`): `I` opens the inventory, `back` closes a panel, Ctrl+Z undoes. Action shortcuts follow the game's input map (so they rebind and work on a pad); key shortcuts name a key code. Put the piece on the slot whose subtree owns them.

`import { createShortcuts } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/canvas.ts`).

```ts
createShortcuts(map: () => Record<string, { on: Shortcut; run: (e: UiEvent) => void; when?: (() => boolean) | undefined }>)
```
