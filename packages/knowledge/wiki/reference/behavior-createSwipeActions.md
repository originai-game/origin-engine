<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createSwipeActions"></a>
### `createSwipeActions`

Swipe actions on a row (ui-sdk's `createSwipeActions`): a mail row's archive, a quest's abandon. A swipe left or right past `threshold` px runs that side's action; the keys run them from the row's buttons.

`import { createSwipeActions } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/manipulation.ts`).

```ts
createSwipeActions(options: { onSwipe: (side: "left" | "right", why: Why) => void; sides?: readonly ("left" | "right")[] | undefined })
```
