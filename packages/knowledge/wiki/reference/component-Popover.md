<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Popover"></a>
### `Popover`

Content by its trigger (NSH base's `Popover`: a filter, a quick detail), the `PopoverPrimitive` dressed by the pack: the panel (`Popover.frame`), which pops in by its own `starting:`.

`import { Popover } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/popover.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | A stable id: the probe's `#id`, and with no `open` its own state is checkpointed. |
| `label?` | `string \| undefined` | What screen readers call it. |
| `class?` | `string \| undefined` | Classes of the document that uses it, on its panel. |
| `trigger?` | `any` | What opens it: a control its presses go to. |
| `children?` | `any` |  |

A piece of a panel: drawn on a panel's ground.

Fixtures: `default`.
