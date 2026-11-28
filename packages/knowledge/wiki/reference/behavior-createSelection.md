<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createSelection"></a>
### `createSelection`

The selection rules of a listbox for a `string[]` selection (ui-sdk's `createSelection`): `choose` selects one, `toggle` adds or removes one (Space, Ctrl+press), `extend` selects a Shift range from the anchor, `toggleAll` is Ctrl+A. In single mode `toggle` clears the chosen one and `extend` chooses. `max` caps a multiple selection, so a fifth pick on a four-slot loadout is refused.

`import { createSelection } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/selection.ts`).

```ts
createSelection(options: SelectionOptions)
```

`SelectionOptions`:

| Field | Type | What |
|---|---|---|
| `set` | `(value: string[], why: Why) => boolean` | Asks for a new selection; answers whether it went through. Pass the primitive's change: `(v, why) => change("value", v, why)`. |
| `get` | `() => readonly string[]` | The selected keys now. |
| `order` | `() => readonly string[]` | Every key in list order, for ranges and select all. |
| `multiple?` | `(() => boolean) \| undefined` | More than one can be selected (false). |
| `selectable?` | `((key: string) => boolean) \| undefined` | Whether a key can be chosen, toggled or added to a range (every one). |
| `max?` | `(() => number) \| undefined` | At most this many (multiple only): a loadout's four slots. |
