import { Text, createChange, createToggle, definePrimitive, type ChangeDetails, type Checked, type HostProps, type UiChild } from "@origingame/engine/ui";

export interface CheckboxOptions {
  /** Checked or not. Given, the game owns it: a press reports the next value with `onCheckedChange`, and the checkbox shows what the game passes back. Left out, the checkbox keeps its own, from `defaultChecked`. */
  checked?: boolean | undefined;
  /** Its first value when the checkbox keeps its own (no `checked`). Default false. */
  defaultChecked?: boolean | undefined;
  /** Neither (a "select all" over a partial selection), over `checked`: screen readers say mixed, and a press asks for checked. */
  indeterminate?: boolean | undefined;
  /** It cannot be used: presses and the focus pass it by, and `disabled:` styles apply. Default false. */
  disabled?: boolean | undefined;
  /** It shows its value and takes the focus, but a press does not change it. Default false. */
  readOnly?: boolean | undefined;
  /** Its value fails the game's checks: screen readers say invalid, and `aria-invalid:` styles apply. */
  invalid?: boolean | undefined;
  /** The value a press asks for: `true` from unchecked and from indeterminate, `false` from checked. */
  onCheckedChange?: ((checked: boolean, details: ChangeDetails) => void) | undefined;
}

/**
 * The checkbox's primitive (ui-sdk's `checkboxPrimitive`): `Root` (role
 * checkbox, the press target), `Indicator` (the socket), `Mark` (the mark
 * set in it while checked) and `Dash` (the indeterminate bar), built on
 * `createToggle`.
 */
export const CheckboxPrimitive = definePrimitive({
  name: "Checkbox",
  options: { checked: "boolean", defaultChecked: "boolean", indeterminate: "boolean", disabled: "boolean", readOnly: "boolean", onCheckedChange: "callback" },
  state: (o: CheckboxOptions) => ({
    checked: (o.indeterminate ? "mixed" : (o.checked ?? o.defaultChecked ?? false)) as Checked,
    disabled: o.disabled === true,
    readOnly: o.readOnly === true,
    invalid: o.invalid === true,
  }),
  sync: (o) => ({
    disabled: o.disabled === true,
    readOnly: o.readOnly === true,
    invalid: o.invalid === true,
    ...(o.indeterminate ? { checked: "mixed" as Checked } : o.checked === undefined ? {} : { checked: o.checked }),
  }),
  api: (ctx) => {
    const change = createChange(ctx);
    return createToggle({
      checked: () => ctx.store().checked,
      setChecked: (v, why) => change("checked", v, why),
      disabled: () => ctx.store().disabled,
      readOnly: () => ctx.store().readOnly,
    });
  },
  slots: (slot) => ({
    root: slot({
      role: "checkbox",
      focus: "self",
      class: "@Layout.content focus-visible:@Focus.ring group/checkbox flex-row items-center justify-between gap-4 min-h-control-lg py-xs px-3 -mx-3 text-lg font-semibold transition duration-instant",
      attrs: (s) => ({ haptic: "tick", invalid: s.invalid }),
      use: (api) => [api.control],
    }),
    indicator: slot({
      attrs: (s) => ({ checked: s.checked, disabled: s.disabled, invalid: s.invalid, hidden: true }),
    }),
    dash: slot({ class: "animate-stamp", present: (s) => s.checked === "mixed" }),
    mark: slot({ class: "animate-stamp", present: (s) => s.checked === true }),
  }),
  agent: { actions: ["setChecked", "toggle"], args: { setChecked: "boolean" } },
});

export interface CheckboxProps extends CheckboxOptions, Omit<HostProps, keyof CheckboxOptions> {
  /** A stable id: the probe's `#id`, and with no `checked` its own value is checkpointed. */
  id?: string | undefined;
  /** What a screen reader calls it when its children have no text that says it. */
  label?: string | undefined;
  /** What it does, read by a screen reader after its name. */
  description?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
  /** The label, at the row's start, before the socket. */
  children?: any;
}

/**
 * Lets the player turn one option on or off by pressing it, holding a checked, unchecked or indeterminate value with its label beside the box.
 * A control that is checked, unchecked or indeterminate, sized for a pad
 * and a TV, as a settings row: its label at the start and, at the end, a
 * recessed socket where a gold mark is set while checked and a gold bar
 * while indeterminate (`Checkbox.root`, `.indicator`, `.mark`, `.dash`);
 * the whole row is the press target and takes the selection bar.
 *
 * Also known as: tick box, check box, checkmark, option toggle, opt in, select all.
 */
export function Checkbox(props: CheckboxProps): UiChild {
  return (
    <CheckboxPrimitive.Root {...props}>
      {props.children}
      <CheckboxPrimitive.Indicator>
        <CheckboxPrimitive.Dash />
        <CheckboxPrimitive.Mark />
      </CheckboxPrimitive.Indicator>
    </CheckboxPrimitive.Root>
  );
}

const change = () => {};

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<CheckboxProps>> = {
  checked: { checked: true, onCheckedChange: change, children: () => <Text>Auto-loot gold and crafting materials</Text> },
  unchecked: { onCheckedChange: change, children: () => <Text>Show damage numbers</Text> },
  indeterminate: { indeterminate: true, onCheckedChange: change, children: () => <Text>Claim all rewards (3 of 7)</Text> },
  invalid: { invalid: true, onCheckedChange: change, children: () => <Text>I accept the tournament rules</Text> },
  disabled: { checked: true, disabled: true, onCheckedChange: change, children: () => <Text>Cloud saves (sign in first)</Text> },
};
