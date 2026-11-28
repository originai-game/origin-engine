<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createConnect"></a>
### `createConnect`

Edges between nodes (ui-sdk's `createConnect`): a skill tree's prerequisites, a crafting graph, a tech tree. It answers each edge's polyline from the nodes' centres (for a `Line`), which nodes a node leads to and comes from, and whether a node is reachable given the unlocked set (the game still decides what unlocking costs).

`import { createConnect } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/canvas.ts`).

```ts
createConnect(options: { edges: () => readonly Edge[]; center: (node: string) => readonly [number, number] | undefined })
```

`Edge`:

| Field | Type | What |
|---|---|---|
| `from` | `string` |  |
| `to` | `string` |  |
