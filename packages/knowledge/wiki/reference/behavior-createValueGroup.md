<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createValueGroup"></a>
### `createValueGroup`

A value one of a set holds (ui-sdk's radio group, tabs and segmented control): radios, tabs, a segmented control's segments, a difficulty row. Each `item` piece is keyed by its part's `value` and says whether it is the one (`checked` and `selected`); a press asks for its value. With `followFocus`, the arrows of its roving group pick as they move (WAI-ARIA's automatic activation, as tab lists do); otherwise the focus moves and `confirm` or a press picks. `required` (the default) never empties it: pressing the chosen one again does nothing.

`import { createValueGroup } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/forms.ts`).

```ts
createValueGroup(options: { value: () => string | null; setValue: (value: string | null, why: Why) => boolean; disabled?: ((value: string) => boolean) | undefined; followFocus?: (() => boolean) | undefined; required?: (() => boolean) | undefined; /** The a11y states an item reports: `checked` (a radio), `selected` (a tab, a segment) or both (the default). */ states?: readonly ("checked" | "selected")[] | undefined; })
```
