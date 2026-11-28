<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Collapsible"></a>
### `Collapsible`

A section whose content is shown or left out (NSH base's `Collapsible`), the `CollapsiblePrimitive` dressed by the pack: the header (`Collapsible.trigger`), the chevron that turns (`Collapsible.chevron`) and the content, which enters and leaves by `Collapsible.panel`.

`import { Collapsible } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/collapsible.tsx`).

| Prop | Type | What |
|---|---|---|
| `title` | `string` | The header's text. |
| `id?` | `string \| undefined` | A stable id: the probe's `#id`, and with no `open` its own state is checkpointed. |
| `class?` | `string \| undefined` | Classes of the document that uses it. |
| `children?` | `any` |  |

Pack slots: `Collapsible.chevron`, `Collapsible.panel`, `Collapsible.trigger`.

A piece of a panel: drawn on a panel's ground.

Fixtures: `open`, `closed`.
