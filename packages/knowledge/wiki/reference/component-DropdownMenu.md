<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-DropdownMenu"></a>
### `DropdownMenu`

A list of actions its trigger opens (NSH base's `Menu`; a dropdown menu on a button), the `MenuPrimitive` dressed by the pack: the popup (`Menu.frame`), which pops in by its own `starting:`, follows the trigger's box, shifted inside the screen.

`import { DropdownMenu } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/menu.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | A stable id: the probe's `#id`, and with no `open` its own state is checkpointed. |
| `label?` | `string \| undefined` | What screen readers call it ("Account"). |
| `class?` | `string \| undefined` | Classes of the document that uses it, on its popup. |
| `trigger?` | `any` | What opens it: a control its presses go to (a `Button`, a hero's portrait). |
| `children?` | `any` | Its `MenuItem`s, `MenuSeparator`s and `MenuLabel`s, arranged freely. |

Pack slots: `Menu.indicator`, `Menu.label`, `Menu.separator`, `Menu.shortcut`.

A piece of a panel: drawn on a panel's ground.

Fixtures: `default`, `closed`.
