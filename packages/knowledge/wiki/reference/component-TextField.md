<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-TextField"></a>
### `TextField`

A labelled single-line text field, the `FieldPrimitive` dressed by the pack: the label (`Field.label`, with a required mark), the field box (`Field.frame`, every state), and under it the description (`Field.hint`), or the error while there is one (`Field.error`), and a character count when it has a `maxLength`.

`import { TextField } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/field.tsx`).

| Prop | Type | What |
|---|---|---|
| `label` | `string` | The field's visible label, also its name for screen readers. |
| `placeholder?` | `string \| undefined` |  |
| `description?` | `string \| undefined` | A line under the field explaining it; replaced by `error` while there is one. |
| `required?` | `boolean \| undefined` | A mark after the label; the game still checks the value. |
| `type?` | `"text" \| "password" \| "number" \| "email" \| "url" \| "tel" \| "search" \| undefined` |  |
| `readOnly?` | `boolean \| undefined` |  |
| `autofocus?` | `boolean \| undefined` |  |
| `id?` | `string \| undefined` | A stable id: the probe's `#id`, and with no `value` its own text is checkpointed. |
| `class?` | `string \| undefined` | Classes after the field group's own. |

A piece of a panel: drawn on a panel's ground.

Fixtures: `default`, `described`, `error`, `disabled`.
