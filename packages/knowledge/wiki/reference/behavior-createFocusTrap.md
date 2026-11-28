<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createFocusTrap"></a>
### `createFocusTrap`

A modal focus trap (ui-sdk's modal layer): while `active`, the focus stays inside the slot (Tab, the arrows and the d-pad go round in it), screen readers see only it, `back` and Escape reach `onBack`, and when it goes the focus returns where it was. og-ui-next keeps the stack of modals, so traps nest (a confirm over a settings sheet over a pause menu) and a snapshot restores them.

`import { createFocusTrap } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/focus.ts`).

```ts
createFocusTrap(options: { active: () => boolean; onBack?: ((e: UiEvent) => void) | undefined })
```
