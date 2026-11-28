<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Tabs"></a>
### `Tabs`

The tab list around `Tab`s (NSH base's `Tabs`), the `TabsPrimitive` dressed by the pack (`Tab.list`): one stop of Tab, at the selected tab; the arrows move among its tabs and select each one they reach.

`import { Tabs } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/tabs.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | A stable id: the probe's `#id`, and with no `value` its own selection is checkpointed. |
| `label?` | `string \| undefined` | What screen readers call the list ("Sections"). |
| `class?` | `string \| undefined` | Classes of the document that uses it, after its own. |
| `children?` | `any` | Its `Tab`s; a game shows the selected tab's content beside it, or in `TabsPrimitive.Panel`s. |

Pack slots: `Tab.count`, `Tab.indicator`.

A piece of a panel: drawn on a panel's ground.

Fixtures: `default`.
