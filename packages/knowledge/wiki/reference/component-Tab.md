<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Tab"></a>
### `Tab`

One tab of a `Tabs` list: the pack dresses it (`Tab.item`) and the mark under the selected one (`Tab.mark`), which slides from the tab it replaces (`Tab.indicator`). A count beside its label is a `Text` of `packClass("Tab", "count")`, lit while selected.

`import { Tab } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/tabs.tsx`).

| Prop | Type | What |
|---|---|---|
| `value` | `string` | Its value, unique in its list. |
| `disabled?` | `boolean \| undefined` |  |
| `label?` | `string \| undefined` | What a screen reader calls it when its children have no text that says it (an icon). |
| `description?` | `string \| undefined` |  |
| `class?` | `string \| undefined` | Classes of the document that uses it, after its own. |
| `children?` | `any` |  |

Pack slots: `Tab.count`, `Tab.indicator`.

A piece of a panel: drawn on a panel's ground.

Fixtures: `default`.
