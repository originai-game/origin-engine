<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createFocusRecovery"></a>
### `createFocusRecovery`

Where the focus goes when the part that has it leaves (ui-sdk's `createFocusRecovery`): a slot sold out of a shop, an item dropped from a list, a toast dismissed. Call `removed(key, keys)` with the key that left and the keys before it left; the focus moves to the next one, else the previous, else `fallback`.

`import { createFocusRecovery } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/focus.ts`).

```ts
createFocusRecovery<S extends FocusState>(store: Store<S>, options?: { fallback?: (() => string | undefined) | undefined })
```

`FocusState`:

| Field | Type | What |
|---|---|---|
| `focused` | `string \| null` | The key of the part with the tab stop (the one focused last), or null. |
| `focusAsk?` | `{ key: string; ask: string } \| null \| undefined` | A part asked to take the focus: its key and the request. |
