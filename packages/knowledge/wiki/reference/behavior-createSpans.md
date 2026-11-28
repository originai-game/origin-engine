<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createSpans"></a>
### `createSpans`

Ranges on one track (ui-sdk's `createSpans`): a level range filter, a day-night schedule, a timeline's clips. Each thumb is one end; a thumb cannot pass its neighbour, and `minGap` keeps them apart.

`import { createSpans } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/manipulation.ts`).

```ts
createSpans(options: { values: () => readonly number[]; setValues: (values: number[], why: Why) => boolean; min: () => number; max: () => number; step: () => number; minGap?: (() => number) | undefined; })
```
