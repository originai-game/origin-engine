<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createRovingFocus"></a>
### `createRovingFocus`

One tab stop for a group's items, the arrows, the d-pad and the stick among them, as the WAI-ARIA practices ask of toolbars, listboxes, tab lists and radio groups (ui-sdk's `createRovingFocus`). og-ui-next does the moving (`focusGroup`, `focusRoving`, `focusMemory`): Tab enters the group at its selected, checked or last member; this adds Home and End, keeps the stop in state under `focused`, and can move it (`focus(key)`).

```ts const roving = createRovingFocus(ctx.store, { keys: () => ids(), orientation: () => "horizontal" }); // root: use: [roving.group], item: use: [roving.item] ```

`import { createRovingFocus } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/focus.ts`).

```ts
createRovingFocus<S extends FocusState>(store: Store<S>, options: RovingFocusOptions)
```

`FocusState`:

| Field | Type | What |
|---|---|---|
| `focused` | `string \| null` | The key of the part with the tab stop (the one focused last), or null. |
| `focusAsk?` | `{ key: string; ask: string } \| null \| undefined` | A part asked to take the focus: its key and the request. |

`RovingFocusOptions`:

| Field | Type | What |
|---|---|---|
| `orientation?` | `(() => Orientation) \| undefined` | Which arrows move among the items (`vertical` by default). The others pass to the layout around it. |
| `loop?` | `(() => boolean) \| undefined` | Moving past an end wraps round (false: it stops, and the d-pad leaves the group). |
| `remember?` | `boolean \| undefined` | The item focused last keeps the stop (true), rather than the preferred one. |
| `keys` | `() => readonly string[]` | Every item's key, in order: what Home, End and typeahead move along. |
| `skip?` | `((key: string) => boolean) \| undefined` | Whether an item takes no focus now (skipped by Home and End, as by the arrows). |
