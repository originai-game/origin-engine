<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-ToastStack"></a>
### `ToastStack`

Short messages that come and go at the top of the screen (NSH base's `ToastStack` and `Toast`), the `ToastPrimitive` dressed by the pack: each enters and leaves by `Toast.frame`, a toned one leads with its mark (`Toast.mark`), and the stack (`Toast.stack`) clears the top safe area. A game puts it on the `toast` layer.

`import { ToastStack } from "@origingame/engine/ui/components"` (kit `controls`, `packages/engine/src/ui/controls/toast.tsx`).

| Prop | Type | What |
|---|---|---|
| `class?` | `string \| undefined` | Classes of the document that uses it, on the stack. |

Fixtures: `default`.
