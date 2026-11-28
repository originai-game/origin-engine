<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createListbox"></a>
### `createListbox`

A highlight that moves through options and filters them as the player types (ui-sdk's `createListbox`): a searchable item list, a command palette, a combobox. The focus stays in the search `Input`; Up and Down (and the d-pad) move the highlight, Enter or `confirm` picks it, Home and End jump. `visible()` is the filtered, ranked list to render.

`import { createListbox } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/selection.ts`).

```ts
createListbox<S extends ListboxState>(store: Store<S>, options: ListboxOptions)
```

`ListboxState`:

| Field | Type | What |
|---|---|---|
| `highlighted` | `string \| null` | The highlighted option's value (the one Enter picks), or null. |
| `query` | `string` | The filter query. |

`ListboxOptions`:

| Field | Type | What |
|---|---|---|
| `items` | `() => readonly ListItem[]` |  |
| `onPick` | `(value: string, why: Why) => void` | Picks the highlighted option (Enter, confirm, a press). |
| `filter?` | `"fuzzy" \| "prefix" \| "contains" \| ((item: ListItem, query: string) => number) \| undefined` | How the query filters: `fuzzy` (the default, ranked), `prefix`, `contains`, or a scorer (0 drops it). |
| `loop?` | `(() => boolean) \| undefined` | Arrows wrap at the ends (true). |
