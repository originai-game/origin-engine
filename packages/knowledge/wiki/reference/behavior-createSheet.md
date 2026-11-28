<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createSheet"></a>
### `createSheet`

A sheet's snap points (ui-sdk's `sheet` and `snap-points`): a drawer, an inventory sheet that pulls up from the bottom, a mobile pause panel. `drag(dy)` follows a finger by its distance (px), `release(vy)` settles on the nearest snap point the fling reaches (a fast one goes to the next), and below the lowest one it dismisses.

`import { createSheet } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/popup.ts`).

```ts
createSheet(options: { /** Snap points as shares of the sheet's height shown, ascending (`[0.4, 1]`). */ snaps: () => readonly number[]; /** The sheet's height in px. */ height: () => number; snap: () => number; setSnap: (share: number, why: Why) => boolean; onDismiss: (why: Why) => void; })
```
