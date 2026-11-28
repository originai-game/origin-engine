<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createToastQueue"></a>
### `createToastQueue`

A queue of toasts (ui-sdk's toast manager): `add` shows one, at most `max` (3) at once, oldest first out; each leaves `duration` seconds after it shows, by the world's clock, paused while `paused()` (the pointer on the region, the pause menu). Toasts are announced politely (`live`).

`import { createToastQueue } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/popup.ts`).

```ts
createToastQueue(options: { now: () => number; max?: number | undefined; paused?: (() => boolean) | undefined })
```
