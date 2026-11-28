<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createTree"></a>
### `createTree`

A tree's keys (the WAI-ARIA tree pattern, ui-sdk's tree): Up and Down move along the visible rows, Right opens a closed branch or steps into it, Left closes an open one or steps to the parent, Home and End to the ends, `*` opens every sibling. `expand(value, open)` changes the open set through `setExpanded` (the primitive's change).

`import { createTree } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/selection.ts`).

```ts
createTree<S extends TreeState>(store: Store<S>, options: { nodes: () => readonly TreeNode[]; setExpanded: (value: string[], why: Why) => boolean; focus: (value: string) => void; })
```

`TreeNode`:

| Field | Type | What |
|---|---|---|
| `value` | `string` |  |
| `label` | `string` |  |
| `children?` | `readonly TreeNode[] \| undefined` |  |
| `disabled?` | `boolean \| undefined` |  |

`TreeState`:

| Field | Type | What |
|---|---|---|
| `expanded` | `string[]` |  |
| `focused` | `string \| null` |  |
