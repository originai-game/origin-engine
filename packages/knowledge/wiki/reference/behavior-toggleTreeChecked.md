<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-toggleTreeChecked"></a>
### `toggleTreeChecked`

The leaves checked after toggling `value` (ui-sdk's `toggleTreeChecked`): a branch checks or clears every leaf under it.

`import { toggleTreeChecked } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/selection.ts`).

```ts
toggleTreeChecked(nodes: readonly TreeNode[], checked: readonly string[], value: string): string[]
```

`TreeNode`:

| Field | Type | What |
|---|---|---|
| `value` | `string` |  |
| `label` | `string` |  |
| `children?` | `readonly TreeNode[] \| undefined` |  |
| `disabled?` | `boolean \| undefined` |  |
