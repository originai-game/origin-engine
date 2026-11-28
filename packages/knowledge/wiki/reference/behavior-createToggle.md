<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createToggle"></a>
### `createToggle`

A control that is on or off (ui-sdk's `toggleControl`): a switch, a checkbox, a toggle button, a checkable menu item. Its `control` piece says it is checked (or `pressed`, with `as: "pressed"`) and disabled, and a press, Enter, Space, `confirm`, a screen reader or the probe's `activate` asks for the next value: `true` from unchecked and from mixed, `false` from checked. A read-only one says so and refuses.

```ts const toggle = createToggle({ checked: () => s().checked, setChecked: (v, why) => change("checked", v, why) }); // root: role: "switch", use: [toggle.control] ```

`import { createToggle } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/forms.ts`).

```ts
createToggle(options: { checked: () => Checked; setChecked: (checked: boolean, why: Why) => boolean; disabled?: (() => boolean) | undefined; readOnly?: (() => boolean) | undefined; /** The a11y prop it reports through: `checked` (a switch, a checkbox; the default) or `pressed` (a toggle button). */ as?: "checked" | "pressed" | undefined; })
```
