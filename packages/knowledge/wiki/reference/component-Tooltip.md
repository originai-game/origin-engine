<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Tooltip"></a>
### `Tooltip`

A hint over its trigger (NSH base's `Tooltip`), the `TooltipPrimitive` dressed by the pack: the bubble (`Tooltip.frame`) stands centred over the trigger's box wherever it moves.

`import { Tooltip } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/tooltip.tsx`).

| Prop | Type | What |
|---|---|---|
| `text` | `string` | What it says. |
| `id?` | `string \| undefined` | A stable id: the probe's `#id`. |
| `class?` | `string \| undefined` | Classes of the document that uses it, on its bubble. |
| `children?` | `any` | The trigger. |

A piece of a panel: drawn on a panel's ground.

Fixtures: `default`.
