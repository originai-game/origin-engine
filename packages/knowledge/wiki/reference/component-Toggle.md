<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Toggle"></a>
### `Toggle`

A button that is on or off (NSH base's `Toggle`), alone or in a `ToggleGroup`: the `TogglePrimitive` dressed by the pack (`@Toggle.item`, `aria-pressed:` while on).

`import { Toggle } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/toggle.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | A stable id: the probe's `#id`, and with no `pressed` its own value is checkpointed. |
| `label?` | `string \| undefined` | What a screen reader calls it when its children have no text that says it (an icon). |
| `class?` | `string \| undefined` | Classes of the document that uses it, after its own. |
| `children?` | `any` |  |

A piece of a panel: drawn on a panel's ground.

Fixtures: `segmented`.
