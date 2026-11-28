<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-fuzzyScore"></a>
### `fuzzyScore`

How well `text` matches `query`, from 0 (no match) to 1 (the same text), ignoring case and accents: the whole text, then a prefix, a word that starts with the query, any substring, then its letters in order. What a searchable item list or a command palette ranks by.

`import { fuzzyScore } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/text.ts`).

```ts
fuzzyScore(text: string, query: string): number
```
