<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Accordion"></a>
### `Accordion`

Stacked sections that expand and collapse (NSH base's `Accordion`), one at a time unless `multiple`, the `AccordionPrimitive` dressed as collapsibles in the pack's `Accordion.item`; the arrows move between their headers.

`import { Accordion } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/collapsible.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | A stable id: the probe's `#id`, and with no `value` its own state is checkpointed. |
| `class?` | `string \| undefined` | Classes of the document that uses it. |

Pack slots: `Collapsible.chevron`, `Collapsible.panel`, `Collapsible.trigger`.

A piece of a panel: drawn on a panel's ground.

Fixtures: `open`, `closed`.
