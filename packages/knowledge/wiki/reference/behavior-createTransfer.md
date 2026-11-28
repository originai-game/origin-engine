<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createTransfer"></a>
### `createTransfer`

Moving items between two lists (ui-sdk's `createTransfer`): a party picker's bench and squad, a crafting queue. `transfer(keys, to)` moves them, `canTransfer` checks a cap.

`import { createTransfer } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/manipulation.ts`).

```ts
createTransfer(options: { lists: () => Record<string, readonly string[]>; setLists: (lists: Record<string, string[]>, why: Why) => boolean; max?: ((list: string) => number | undefined) | undefined; })
```
