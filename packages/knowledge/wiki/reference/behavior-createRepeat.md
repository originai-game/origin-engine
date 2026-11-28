<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createRepeat"></a>
### `createRepeat`

Repeat on hold (ui-sdk's `bindRepeat`): a held stepper, a held shop "+1", a scroll arrow. It acts once on press, again after `delay` (0.4 s), then every `interval` (0.05 s), by the world's clock: call `tick` each tick with the time. A held `confirm` repeats as a held press does.

`import { createRepeat } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/manipulation.ts`).

```ts
createRepeat(options: { run: (why: Why) => void; now: () => number; delay?: number | undefined; interval?: number | undefined; disabled?: (() => boolean) | undefined })
```
