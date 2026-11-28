<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createStickToBottom"></a>
### `createStickToBottom`

A log that stays at its bottom as lines arrive (ui-sdk's `createStickToBottom`): a chat, a combat log, a console. While the player is at the bottom, new lines keep it there; once they scroll up it stays put and `away()` is true (show a "new messages" button that calls `toBottom`).

`import { createStickToBottom } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/canvas.ts`).

```ts
createStickToBottom()
```
