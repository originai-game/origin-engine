<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Command"></a>
### `Command`

A searchable list of actions or items (ui-sdk's `Command`), the `CommandPrimitive` dressed by the pack: its frame (`Command.frame`), the search field (`Field.frame`), the group headings (`Command.label`), each item (`Command.item`, `data-highlighted:` on the one Enter chooses) and the line for no match (`Command.empty`).

`import { Command } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/command.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | A stable id: the probe's `#id`. |
| `label?` | `string \| undefined` | What screen readers call the search ("Search items"). |
| `placeholder?` | `string \| undefined` |  |
| `empty?` | `string \| undefined` | What it says when nothing matches. |
| `autofocus?` | `boolean \| undefined` |  |
| `class?` | `string \| undefined` | Classes of the document that uses it, on its frame. |

Pack slots: `Command.empty`, `Command.frame`, `Command.item`, `Command.label`, `Field.frame`.

A piece of a panel: drawn on a panel's ground.

Fixtures: `default`, `filtered`, `no match`.
