<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createArea"></a>
### `createArea`

A value in two dimensions (ui-sdk's `createArea`): a colour's saturation and lightness, a stick's calibration, a minimap's look point. A drag sets both from the pointer in the box; the arrows step x and y.

`import { createArea } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/manipulation.ts`).

```ts
createArea(options: { value: () => readonly [number, number]; setValue: (value: [number, number], why: Why) => boolean; step?: (() => number) | undefined; })
```
