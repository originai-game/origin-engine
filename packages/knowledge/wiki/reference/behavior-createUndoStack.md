<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createUndoStack"></a>
### `createUndoStack`

An undo history of values (ui-sdk's `createUndoStack`): `push` records one, `undo` and `redo` step through them, `limit` (100) caps it. For an editor's Ctrl+Z: a loadout, a level editor's palette, a key binding.

`import { createUndoStack } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/change.ts`).

```ts
createUndoStack<T>(initial: T, options?: { limit?: number })
```
