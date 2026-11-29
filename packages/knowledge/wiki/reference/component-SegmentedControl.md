<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-SegmentedControl"></a>
### `SegmentedControl`

One of a few options, side by side in a well (ui-sdk's `SegmentedControl`, rune-kit's segmented control), the `SegmentedControlPrimitive` dressed by the pack as a toggle group (`ToggleGroup.frame`, `Toggle.item`, `checked:` on the chosen one).

`import { SegmentedControl } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/segmented-control.tsx`).

| Prop | Type | What |
|---|---|---|
| `options` | `readonly SegmentedOption[]` |  |
| `id?` | `string \| undefined` | A stable id: the probe's `#id`, and with no `value` its own choice is checkpointed. |
| `label?` | `string \| undefined` | What screen readers call it ("Range"). |
| `class?` | `string \| undefined` | Classes of the document that uses it, after its own. |

Each `SegmentedOption`:

| Field | Type | What |
|---|---|---|
| `value` | `string` |  |
| `label` | `string` |  |
| `disabled?` | `boolean \| undefined` |  |

A piece of a panel: drawn on a panel's ground.

Fixtures: `default`, `disabled`.
