<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Toolbar"></a>
### `Toolbar`

A bar of controls (NSH base's `Toolbar`: a player's transport, a palette of tools), the `ToolbarPrimitive` dressed by the pack (`Toolbar.frame`).

`import { Toolbar } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/toolbar.tsx`).

| Prop | Type | What |
|---|---|---|
| `label?` | `string \| undefined` | What screen readers call the toolbar ("Formatting"), when a screen has more than one. |
| `class?` | `string \| undefined` | Classes of the document that uses it, after its own. |
| `children?` | `any` | Its `Button`s, `Toggle`s, `ToggleGroup`s and `ToolbarSeparator`s. |

A piece of a panel: drawn on a panel's ground.

Fixtures: `default`.
