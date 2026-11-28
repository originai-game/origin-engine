<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Slider"></a>
### `Slider`

A value picked along a track (NSH base's `Slider`: a volume, a sensitivity), the `SliderPrimitive` dressed by the pack: its track (`Slider.track`), the filled range (`Slider.range`) and the thumb (`Slider.thumb`).

`import { Slider } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/slider.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | A stable id: the probe's `#id`, and with no `value` its own value is checkpointed. |
| `label?` | `string \| undefined` | What a screen reader calls it ("Music volume"). |
| `valueText?` | `string \| undefined` | The value as words for screen readers ("80%"). |
| `class?` | `string \| undefined` | Classes of the document that uses it, after its own. |

A piece of a panel: drawn on a panel's ground.

Fixtures: `default`, `empty`, `full`, `disabled`.
