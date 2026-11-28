<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createInputHistory"></a>
### `createInputHistory`

Up and Down through what was entered before (ui-sdk's `createInputHistory`): a chat box, a console's commands. `push` records an entry; `back` and `forward` answer the text to show, keeping the draft the player was writing.

`import { createInputHistory } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/canvas.ts`).

```ts
createInputHistory(options?: { limit?: number | undefined })
```
