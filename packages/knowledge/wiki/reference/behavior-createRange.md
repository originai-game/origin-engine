<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createRange"></a>
### `createRange`

A value along a track (ui-sdk's `createMove` on one axis, the slider's logic): a press or drag sets it from where the pointer is on the track, the arrow keys, Page Up and Down, Home and End step it, the d-pad steps it too (og-ui-next sends Left and Right to a focused slider). Its piece goes on the track; `share()` is where the thumb sits, 0 to 1.

`import { createRange } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/manipulation.ts`).

```ts
createRange(options: RangeOptions)
```

`RangeOptions`:

| Field | Type | What |
|---|---|---|
| `value` | `() => number` |  |
| `min` | `() => number` |  |
| `max` | `() => number` |  |
| `step` | `() => number` |  |
| `setValue` | `(value: number, why: Why) => boolean` |  |
| `onCommit?` | `((value: number, why: Why) => void) \| undefined` | The change ended (a drag let go, a key's step): once. |
| `disabled?` | `(() => boolean) \| undefined` |  |
| `vertical?` | `(() => boolean) \| undefined` |  |
