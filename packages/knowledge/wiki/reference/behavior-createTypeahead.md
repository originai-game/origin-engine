<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createTypeahead"></a>
### `createTypeahead`

Typeahead as the WAI-ARIA practices describe it for menus, listboxes and trees (ui-sdk's `createTypeahead`): typed characters build a query that clears `timeout` seconds (0.5) after the last one, by the world's clock, and the next item whose label starts with it matches. Pressing the same character again steps through the items that start with it.

`now` is the world's time in seconds (`() => useClock()().tick * useClock()().dt` in a component). Answers `search(key, labels, current)`, the index to focus or -1, with `reset()` and `active()` (a query is in progress, so Space continues it rather than pressing).

`import { createTypeahead } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/text.ts`).

```ts
createTypeahead(now: () => number, timeout = 0.5)
```
