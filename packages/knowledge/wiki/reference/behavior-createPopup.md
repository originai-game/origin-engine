<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createPopup"></a>
### `createPopup`

Anything that opens by a trigger (ui-sdk's `createPopup`): a menu, a select's list, a popover, a tooltip, a context menu. It gives three pieces: `trigger` (a press toggles it; it says it is expanded; it is what the content anchors to), `content` (anchored, kept inside the screen, modal when asked, closed by `back`), and `outside` (a spotlight under it that takes the presses outside and closes it). Closing returns the focus to the trigger (og-ui-next's modal stack).

`import { createPopup } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/popup.ts`).

```ts
createPopup(options: PopupOptions)
```

`PopupOptions`:

| Field | Type | What |
|---|---|---|
| `id` | `string` | The instance's id: names the trigger and the content for anchoring. |
| `open` | `() => boolean` | Whether it is open now. |
| `setOpen` | `(open: boolean, why: Why) => boolean` | Asks to open or close; the primitive's change: `(v, why) => change("open", v, why)`. |
| `modal?` | `(() => boolean) \| undefined` | It takes the focus and traps it while open (a menu, a select, a dialog); a tooltip does not. |
| `placement?` | `(() => Placement) \| undefined` |  |
| `dismissOutside?` | `(() => boolean) \| undefined` | A press outside closes it (true). |
| `dismissBack?` | `(() => boolean) \| undefined` | `back` and Escape close it (true). |
| `hover?` | `{ delay: number; closeDelay?: number \| undefined } \| undefined` | It opens while the pointer rests on the trigger or the focus is on it, after `delay` seconds (a tooltip, a hover card). |
| `now?` | `(() => number) \| undefined` | The world's time in seconds, for the hover delays. |
