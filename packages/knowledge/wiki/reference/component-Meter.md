<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Meter"></a>
### `Meter`

A track whose fill wears its value's region: good, middling or poor. The pack draws its track (`Progress.track`); the fill is the region's colour, not the pack's drawn range, whose art has one colour of its own.

`import { Meter } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/meter.tsx`).

| Prop | Type | What |
|---|---|---|
| `value` | `number` |  |
| `min?` | `number \| undefined` | The range; default 0 to 1. |
| `max?` | `number \| undefined` |  |
| `region?` | `"optimum" \| "suboptimum" \| "poor" \| undefined` | Where the value lies against the meter's optimum, as the game judges it: the fill wears its colour. |
| `class?` | `string \| undefined` |  |
| `label?` | `string \| undefined` |  |

Pack slots: `Bar.fill`, `Progress.track`.

A piece of a panel: drawn on a panel's ground.

Fixtures: `optimum`, `suboptimum`, `poor`.
