<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createLasso"></a>
### `createLasso`

A lasso: dragging a box over a grid selects what it covers (ui-sdk's `createLasso`), for selecting many units, cells or tiles at once. Give it each candidate's box (`x y w h` in surface px, as `UiEvent.value` reports them) and it answers the keys inside the drag's rectangle.

`import { createLasso } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/selection.ts`).

```ts
createLasso()
```
