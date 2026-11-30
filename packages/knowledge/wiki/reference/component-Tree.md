<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Tree"></a>
### `Tree`

A HUD plate of rows (ui-sdk's `Tree`), the `TreePrimitive`: each row indented by its depth with a faint guide down from its parent; the chosen row is washed in the accent from its leading edge. A leaf has no twisty and keeps its room, so its name lines up with its siblings' that open. A name longer than its row wraps inside it, at any word.

`import { Tree } from "@origingame/engine/ui/components"` (kit `screens`, `packages/engine/src/ui/screens/tree.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | A stable id: the probe's `#id`, and with no `expanded` its own open branches are checkpointed. |
| `label` | `string` | The tree's accessible name. |
| `class?` | `string \| undefined` | Classes after its own. |

Pack slots: `Panel.frame.flush`.

Fixtures: `default`, `overflow`.

Actions: `confirm` (Open or select).
