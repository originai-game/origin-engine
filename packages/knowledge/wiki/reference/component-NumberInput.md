<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-NumberInput"></a>
### `NumberInput`

A number stepped up and down (NSH base's `NumberInput`: a quantity to buy, a count to send), the `NumberInputPrimitive` dressed by the pack: its box (`NumberInput.frame`), its figure (`NumberInput.field`) and its buttons (`NumberInput.step`), which repeat while held.

`import { NumberInput } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/number-input.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | A stable id: the probe's `#id`, and with no `value` its own number is checkpointed. |
| `label?` | `string \| undefined` | What a screen reader calls it ("Quantity"). |
| `class?` | `string \| undefined` | Classes of the document that uses it, after its own. |

A piece of a panel: drawn on a panel's ground.

Fixtures: `default`, `at min`, `disabled`.
