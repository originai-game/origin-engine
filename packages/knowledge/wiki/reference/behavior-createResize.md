<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createResize"></a>
### `createResize`

Resizing a panel by its handle (ui-sdk's `createResize`): a splitter between a map and its sidebar, a chat window's edge. A drag of the handle moves the size by its distance, clamped; the arrows step it.

`import { createResize } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/manipulation.ts`).

```ts
createResize(options: { size: () => number; setSize: (size: number, why: Why) => boolean; min: () => number; max: () => number; step?: (() => number) | undefined; vertical?: (() => boolean) | undefined })
```
