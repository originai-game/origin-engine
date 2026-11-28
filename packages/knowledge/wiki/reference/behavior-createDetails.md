<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createDetails"></a>
### `createDetails`

Builds the details a callback receives.

`import { createDetails } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/change.ts`).

```ts
createDetails<Reason extends string>(reason: Reason, options?: ChangeOptions<Reason>): ChangeDetails<Reason>
```

`ChangeDetails`:

| Field | Type | What |
|---|---|---|
| `reason` | `Reason` | Why it changed. |
| `source` | `ChangeSource` | Who caused it. |
| `event` | `UiEvent \| undefined` | The engine event behind it, when an input caused it. |
| `cancel` | `(): void` | Refuses the change: an uncontrolled value stays as it was. |
| `canceled` | `boolean` | Whether a callback refused it. |

`ChangeOptions`:

| Field | Type | What |
|---|---|---|
| `reason?` | `Reason \| undefined` |  |
| `event?` | `UiEvent \| undefined` |  |
| `source?` | `ChangeSource \| undefined` |  |
