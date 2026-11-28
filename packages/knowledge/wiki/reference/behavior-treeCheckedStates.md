<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-treeCheckedStates"></a>
### `treeCheckedStates`

A tree's check states (ui-sdk's `treeCheckedStates`): a branch is checked when all its leaves are, `"mixed"` when some are.

`import { treeCheckedStates } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/selection.ts`).

```ts
treeCheckedStates(nodes: readonly TreeNode[], checked: readonly string[]): Map<string, boolean | "mixed">
```

`TreeNode`:

| Field | Type | What |
|---|---|---|
| `value` | `string` |  |
| `label` | `string` |  |
| `children?` | `readonly TreeNode[] \| undefined` |  |
| `disabled?` | `boolean \| undefined` |  |
