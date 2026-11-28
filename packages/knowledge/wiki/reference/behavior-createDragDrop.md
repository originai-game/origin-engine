<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createDragDrop"></a>
### `createDragDrop`

Drag and drop between containers (an inventory grid, a stash, equip slots, a hotbar, a loot window), by pointer, touch, keys and gamepad: og-ui-next carries the item (a press past the slop, or Enter, Space or `confirm` on a focused one; Escape or `back` puts it back) and reports the target it is let go on. The game states the rule: `accept` says whether the item may go there (a helmet in the head slot), and `occupied` what the target holds; the drop then calls `onMove` with what moved and whether it swapped. Slots carry `data-accepts` while a drag would be accepted there, `data-refuses` while not, so the pack lights them.

`import { createDragDrop } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/manipulation.ts`).

```ts
createDragDrop(options: { /** The slot holding `item`, or undefined. */ placeOf: (item: string) => DropPlace | undefined; /** What the slot holds now, or undefined when it is empty. */ occupant: (place: DropPlace) => string | undefined; /** May `facts.item` go to `facts.to`? Default: yes. */ accept?: ((facts: DragFacts) => boolean) | undefined; /** What happens to what is there: swap (the default), stack, replace, or refuse. */ mode?: ((facts: DragFacts & { occupant: string }) => DropMode) | undefined; /** The move the game makes: `swapped` is what went the other way. */ onMove: (facts: DragFacts & { swapped?: string | undefined; mode: DropMode | "empty" }, why: Why) => void; /** The item being carried changed (null when none). */ onCarry?: ((item: string | null) => void) | undefined; })
```

`DropPlace`:

| Field | Type | What |
|---|---|---|
| `container` | `string` |  |
| `slot` | `string` |  |

`DragFacts`:

| Field | Type | What |
|---|---|---|
| `item` | `string` |  |
| `from` | `DropPlace` |  |
| `to` | `DropPlace` |  |
