<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Select"></a>
### `Select`

One value picked from a list (NSH base's `Select`), the `SelectPrimitive` dressed by the pack: the trigger (`Select.trigger`, `aria-expanded:` while open), the list (`Select.list`), scrollable when long, and each option (`Select.option`, `selected:` for the chosen one).

`import { Select } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/select.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | A stable id: the probe's `#id`, and its own value and open state are checkpointed. |
| `label?` | `string \| undefined` | What screen readers call it ("Quality"). |
| `class?` | `string \| undefined` | Classes of the document that uses it, on its trigger. |

A piece of a panel: drawn on a panel's ground.

Fixtures: `closed`, `open`.
