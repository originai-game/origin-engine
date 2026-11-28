<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createVirtualizer"></a>
### `createVirtualizer`

Only the rows that show (ui-sdk's `createVirtualizer`): a long item list, a leaderboard, a chat log. Feed it the scroller's `onScroll` (`offset`, `viewport`), and `range()` answers the first and last row to render with `overscan` rows either side; `padStart` and `padEnd` are the px to leave above and below them. Rows have a fixed `size`, or `measure(i)` for each.

`import { createVirtualizer } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/canvas.ts`).

```ts
createVirtualizer(options: { count: () => number; size: number | ((index: number) => number); overscan?: number | undefined })
```
