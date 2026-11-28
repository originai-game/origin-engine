<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Radio"></a>
### `Radio`

One option of a `RadioGroup` (NSH base's `Radio`): the pack draws its circle (`Radio.indicator`) and the dot (`Radio.dot`).

`import { Radio } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/radio.tsx`).

| Prop | Type | What |
|---|---|---|
| `value` | `string` | Its value, unique in its group. |
| `disabled?` | `boolean \| undefined` |  |
| `label?` | `string \| undefined` | What a screen reader calls it when its children have no text that says it. |
| `class?` | `string \| undefined` | Classes of the document that uses it, after its own. |
| `children?` | `any` | The label after the circle. |

A piece of a panel: drawn on a panel's ground.

Fixtures: `unchecked`, `checked`, `disabled`.
