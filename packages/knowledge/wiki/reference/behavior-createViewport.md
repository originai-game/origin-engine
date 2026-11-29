<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="behavior-createViewport"></a>
### `createViewport`

Pan and zoom over content larger than its box (ui-sdk's `createViewport`): a world map, a skill tree, a crafting graph. A drag pans, the wheel zooms about the transform origin and a pinch about its focal point; arrows pan and `+`/`-` zoom. `center(x, y)` brings a point (a focused node) to the middle. The content's piece writes its transform as classes-free style.

`import { createViewport } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/canvas.ts`).

```ts
createViewport(options: { value: () => ViewportValue; setValue: (value: ViewportValue, why: Why) => boolean; minZoom?: (() => number) | undefined; maxZoom?: (() => number) | undefined; /** Px an arrow pans (48). */ step?: (() => number) | undefined; /** The transform origin in UI input units, for a pinch's focal point. */ origin?: (() => readonly [number, number]) | undefined; })
```

`ViewportValue`:

| Field | Type | What |
|---|---|---|
| `x` | `number` |  |
| `y` | `number` |  |
| `zoom` | `number` |  |
