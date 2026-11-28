<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-fuzzyFilter"></a>
### `fuzzyFilter`

`fuzzyScore` over an item's label and its keywords (which count a little less, so a label match wins a tie).

`import { fuzzyFilter } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/text.ts`).

```ts
fuzzyFilter(item: { label: string; keywords?: readonly string[] | undefined }, query: string): number
```
