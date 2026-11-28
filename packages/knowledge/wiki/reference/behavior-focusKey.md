<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-focusKey"></a>
### `focusKey`

Moves the focus to the part keyed `key` (a request it answers at the next boundary).

`import { focusKey } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/focus.ts`).

```ts
focusKey(store: Store<FocusState>, key: string): void
```

`FocusState`:

| Field | Type | What |
|---|---|---|
| `focused` | `string \| null` | The key of the part with the tab stop (the one focused last), or null. |
| `focusAsk?` | `{ key: string; ask: string } \| null \| undefined` | A part asked to take the focus: its key and the request. |
