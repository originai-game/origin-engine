<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-fuzzySort"></a>
### `fuzzySort`

`items` that match `query`, best first (a stable sort: equal scores keep their order). `label` reads an item's text; `keywords` its other names.

`import { fuzzySort } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/text.ts`).

```ts
fuzzySort<T>(items: readonly T[], query: string, label: (item: T) => string, keywords?: (item: T) => readonly string[]): T[]
```
