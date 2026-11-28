<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Checkbox"></a>
### `Checkbox`

A control that is checked, unchecked or indeterminate (NSH base's `Checkbox`), the `CheckboxPrimitive` dressed by the pack: its box (`Checkbox.indicator`, whose `checked:` and `indeterminate:` follow it) and the marks inside (`Checkbox.mark`, `Checkbox.dash`).

`import { Checkbox } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/checkbox.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | A stable id: the probe's `#id`, and with no `checked` its own value is checkpointed. |
| `label?` | `string \| undefined` | What a screen reader calls it when its children have no text that says it. |
| `description?` | `string \| undefined` |  |
| `class?` | `string \| undefined` | Classes of the document that uses it, after its own. |
| `children?` | `any` | The label after the box. |

A piece of a panel: drawn on a panel's ground.

Fixtures: `unchecked`, `checked`, `indeterminate`, `disabled`.
