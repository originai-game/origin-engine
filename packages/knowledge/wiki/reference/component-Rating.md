<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="component-Rating"></a>
### `Rating`

A rating of so many stars (ui-sdk's `Rating`: a level's score, a recipe's rating, a review), the `RatingPrimitive` dressed by the pack (`Rating.root`, `Rating.star`, whose `data-on:` lights it).

`import { Rating } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/rating.tsx`).

| Prop | Type | What |
|---|---|---|
| `id?` | `string \| undefined` | A stable id: the probe's `#id`, and with no `value` its own rating is checkpointed. |
| `label?` | `string \| undefined` | What screen readers call it ("Rate this level"). |
| `class?` | `string \| undefined` | Classes of the document that uses it, after its own. |

A piece of a panel: drawn on a panel's ground.

Fixtures: `default`, `empty`, `read only`.
