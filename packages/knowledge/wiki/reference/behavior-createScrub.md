<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createScrub"></a>
### `createScrub`

Scrubbing a value (a replay's timeline, a photo mode's time of day, a map's zoom): a horizontal drag anywhere on the part moves the value by its distance, `perPixel` a px; a stick or held arrow moves it faster the longer it is held (`accel`). Unlike a slider there is no track to hit: the drag is relative.

`import { createScrub } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/manipulation.ts`).

```ts
createScrub(options: { value: () => number; setValue: (value: number, why: Why) => boolean; min: () => number; max: () => number; perPixel?: (() => number) | undefined; /** Units a second a held arrow or stick moves it at first; it doubles each second held. */ speed?: (() => number) | undefined; now: () => number; })
```
