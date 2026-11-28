<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createHoldConfirm"></a>
### `createHoldConfirm`

Hold to confirm (ui-sdk's `bindHold`, with a game's commitment): a destructive action (sell all, delete save, skip cutscene) completes only after the press, Space, Enter or `confirm` is held `seconds`. og-ui-next runs the hold (`hold`, `onHold`): `progress()` is 0 to 1 for a ring or a fill, it falls back to 0 when let go early, and the change reports `reason: "hold"`.

`import { createHoldConfirm } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/manipulation.ts`).

```ts
createHoldConfirm(options: { seconds: () => number; onConfirm: (why: Why) => void; disabled?: (() => boolean) | undefined })
```
