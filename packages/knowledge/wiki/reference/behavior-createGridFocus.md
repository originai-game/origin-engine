<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createGridFocus"></a>
### `createGridFocus`

Focus over a grid of cells by row and column (ui-sdk's `createGridFocus`): an inventory, a level select, a skill grid, a calendar. The arrows and the d-pad move one cell, skipping holes and locked cells; Home and End go to the row's ends, Ctrl+Home and Ctrl+End (and PageUp, PageDown) to the grid's. One tab stop, kept under `focused`. og-ui-next's spatial moves leave the grid at an edge without `wrap`.

`import { createGridFocus } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/focus.ts`).

```ts
createGridFocus<S extends FocusState>(store: Store<S>, options: GridFocusOptions)
```

`FocusState`:

| Field | Type | What |
|---|---|---|
| `focused` | `string \| null` | The key of the part with the tab stop (the one focused last), or null. |
| `focusAsk?` | `{ key: string; ask: string } \| null \| undefined` | A part asked to take the focus: its key and the request. |

`GridFocusOptions`:

| Field | Type | What |
|---|---|---|
| `rows` | `() => readonly (readonly (string \| undefined)[])[]` | The cells' keys by row: `rows()[r][c]`. A hole is undefined (an empty slot is still a key). |
| `wrap?` | `(() => boolean) \| undefined` | Arrows past an edge wrap to the other side of the row or column. |
| `skip?` | `((key: string) => boolean) \| undefined` | Whether a cell takes no focus now (a locked slot). |
