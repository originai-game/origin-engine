<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createReorder"></a>
### `createReorder`

Reordering a list by drag and by keys (ui-sdk's `createReorder`): a loadout's order, a party's marching order, a playlist. A drag of an item onto another puts it in that one's place. By keys and the gamepad, og-ui-next carries it: Enter, Space or `confirm` picks the focused one up, the arrows move among the places, and the same puts it down. Each move reports the new order with `reason: "drag"` or `"step"`, and `message` says where it went for screen readers ("Bow moved to 2 of 4").

`import { createReorder } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/manipulation.ts`).

```ts
createReorder(options: { order: () => readonly string[]; setOrder: (order: string[], why: Why) => boolean; label?: ((key: string) => string) | undefined; })
```
