<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-Button"></a>
### `Button`

A press target (NSH base's `Button`), the `ButtonPrimitive` dressed by the pack: `Button.plate` and `Button.plate.<variant>` dress it, every state included. Its content is a row, centred.

`import { Button } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/button.tsx`).

| Prop | Type | What |
|---|---|---|
| `pressed?` | `boolean \| undefined` | A toggle that is on: screen readers say so, and `aria-pressed:` styles apply. |
| `selected?` | `boolean \| undefined` | The current one of a set (a tab, a page): screen readers say so, and `selected:` styles apply. |
| `disabled?` | `boolean \| undefined` |  |
| `label?` | `string \| undefined` | What a screen reader calls it when its content is not words (an icon). |
| `description?` | `string \| undefined` | What pressing it does, read after its name. |
| `role?` | `string \| undefined` | What it is for screen readers, when not a button (a tab, a menu item). |
| `name?` | `string \| undefined` | Its node name, which tests and the probe find it by (Resume). |
| `id?` | `string \| undefined` | A stable id: the probe's `#id`. |
| `class?` | `string \| undefined` | Classes of the document that uses it; they come after its own, so they win. |
| `tabIndex?` | `number \| undefined` |  |
| `autofocus?` | `boolean \| undefined` | It takes the focus once it shows (a menu's first choice, a dialog's safe one). |
| `onFocus?` | `((e: UiEvent) => void) \| undefined` | It took the focus (a menu entry takes its list's bar). |
| `onPointerMove?` | `((e: UiEvent) => void) \| undefined` | The pointer moved over it. |
| `onLongPress?` | `((e: UiEvent) => void) \| undefined` |  |
| `onAction?` | `Record<string, (e: UiEvent) => void> \| undefined` |  |
| `children?` | `any` |  |

A piece of a panel: drawn on a panel's ground.

Fixtures: `default`, `primary`, `danger`, `warning`, `contrast`, `outline`, `ghost`, `ghost-muted`, `ghost-faint`, `large`, `pressed`, `busy`, `disabled`.
