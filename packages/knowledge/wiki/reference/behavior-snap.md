<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-snap"></a>
### `snap`

`value` clamped to `[min, max]` and snapped to `step` from `min` (ui-sdk's `snapToStep`), without float drift.

`import { snap } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/manipulation.ts`).

```ts
snap(value: number, min: number, max: number, step: number): number
```
