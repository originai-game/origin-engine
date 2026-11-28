<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-visibleTreeRows"></a>
### `visibleTreeRows`

The rows a tree shows, in order (ui-sdk's `visibleTreeRows`): each node, then its children while it is `expanded`.

`import { visibleTreeRows } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/selection.ts`).

```ts
visibleTreeRows(nodes: readonly TreeNode[], expanded: readonly string[]): TreeRow[]
```

`TreeNode`:

| Field | Type | What |
|---|---|---|
| `value` | `string` |  |
| `label` | `string` |  |
| `children?` | `readonly TreeNode[] \| undefined` |  |
| `disabled?` | `boolean \| undefined` |  |

`TreeRow`:

| Field | Type | What |
|---|---|---|
| `node` | `TreeNode` |  |
| `depth` | `number` |  |
| `parent` | `string \| null` |  |
| `branch` | `boolean` | It has children. |
| `expanded` | `boolean` |  |
| `position` | `number` | Its place among its siblings, from 1, and their count (for screen readers). |
| `size` | `number` |  |
