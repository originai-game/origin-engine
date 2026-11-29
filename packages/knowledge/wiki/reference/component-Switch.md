<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Switch"></a>
### `Switch`

A setting that is on or off and takes effect at once (NSH base's `Switch`), the `SwitchPrimitive` dressed by the pack: its track (`Switch.track`), checked fill (`Switch.range`) and the thumb that moves along it (`Switch.thumb`). The track keeps its edge in both states.

`import { Switch } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/switch.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | A stable id: the probe's `#id`, and with no `checked` its own value is checkpointed. |
| `label?` | `string \| undefined` | What a screen reader calls it when its children have no text that says it. |
| `description?` | `string \| undefined` |  |
| `class?` | `string \| undefined` | Classes of the document that uses it, after its own. |
| `children?` | `any` | The label before the track. |

A piece of a panel: drawn on a panel's ground.

Fixtures: `off`, `on`, `disabled`.
