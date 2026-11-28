<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createCommit"></a>
### `createCommit`

A draft that commits on confirm and reverts on back (ui-sdk's `createCommit`): an inline edit, a key rebinding, a slider with Apply. `edit` changes the draft, `commit` hands it to `onCommit` and `revert` drops it.

`import { createCommit } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/change.ts`).

```ts
createCommit<T>(read: () => T, onCommit: (value: T, details: ChangeDetails<"commit" | "imperative">) => void)
```

`ChangeDetails`:

| Field | Type | What |
|---|---|---|
| `reason` | `Reason` | Why it changed. |
| `source` | `ChangeSource` | Who caused it. |
| `event` | `UiEvent \| undefined` | The engine event behind it, when an input caused it. |
| `cancel` | `(): void` | Refuses the change: an uncontrolled value stays as it was. |
| `canceled` | `boolean` | Whether a callback refused it. |
