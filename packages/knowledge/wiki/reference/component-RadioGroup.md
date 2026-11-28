<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-RadioGroup"></a>
### `RadioGroup`

A set the player picks one of (NSH base's `RadioGroup`), the `RadioPrimitive`: one stop of Tab, at the checked radio.

`import { RadioGroup } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/radio.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | A stable id: the probe's `#id`, and with no `value` its own choice is checkpointed. |
| `label?` | `string \| undefined` | What screen readers call the set ("Difficulty"). |
| `class?` | `string \| undefined` | Classes of the document that uses it: its layout (`flex-row` for a row). |
| `children?` | `any` | Its `Radio`s. |

A piece of a panel: drawn on a panel's ground.

Fixtures: `unchecked`, `checked`, `disabled`.
