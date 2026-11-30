<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-AdaptiveSplit"></a>
### `AdaptiveSplit`

Container-query-driven two-pane layout (`@container`): stacks its panes in a single column when narrow and lays them side by side once its own container crosses `at` (`@sm`, `@md`, `@lg`, `@xl`).

`import { AdaptiveSplit } from "@origingame/engine/ui/components"` (kit `layout`, `packages/engine/src/ui/layout/adaptive-split.tsx`).

| Prop | Type | What |
|---|---|---|
| `at?` | `AdaptiveSplitAt \| undefined` | Container width breakpoint at which panes switch from stacked to side by side (`@sm`, `@md`, `@lg`, `@xl`). Default `"md"`. |
| `proportion?` | `AdaptiveSplitProportion \| undefined` | Column proportion when side by side. Default `"wide-start"`. |
| `start` | `() => UiChild` | Leading / top pane content. |
| `end` | `() => UiChild` | Trailing / bottom pane content. |
| `class?` | `string \| undefined` | Extra classes on the `@container` wrapper. |
| `gridClass?` | `string \| undefined` | Extra classes on the inner grid. |
| `startClass?` | `string \| undefined` | Extra classes on the start pane. |
| `endClass?` | `string \| undefined` | Extra classes on the end pane. |
