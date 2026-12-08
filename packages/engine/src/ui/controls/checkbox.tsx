import { Text, createChange, createToggle, definePrimitive, type ChangeDetails, type Checked, type HostProps, type UiChild } from "@origingame/engine/ui";

export interface CheckboxOptions {
  checked?: boolean | undefined;
  defaultChecked?: boolean | undefined;
  /** Shows an indeterminate animated bar instead of a fixed fraction. */
  indeterminate?: boolean | undefined;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  readOnly?: boolean | undefined;
  invalid?: boolean | undefined;
  onCheckedChange?: ((checked: boolean, details: ChangeDetails) => void) | undefined;
}

const CheckboxPrimitive = definePrimitive({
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
      class: "flex-none group/checkbox flex-row items-center justify-between gap-4 min-h-10 py-1.5 px-3 rounded-md text-base font-medium text-zinc-100 hover:bg-white/5 disabled:opacity-40 focus-visible:outline-2 focus-visible:outline-amber-400/80 transition duration-100",
      attrs: (s) => ({ haptic: "tick", invalid: s.invalid }),
      use: (api) => [api.control],
    }),
    indicator: slot({
      class: "flex items-center justify-center size-5 shrink-0 rounded bg-zinc-950/80 border border-white/25 checked:bg-amber-500 checked:border-amber-300 aria-invalid:border-red-400 transition duration-100",
      attrs: (s) => ({ checked: s.checked, disabled: s.disabled, invalid: s.invalid, hidden: true }),
    }),
    dash: slot({ class: "w-2.5 h-0.5 rounded-full bg-zinc-950", present: (s) => s.checked === "mixed" }),
    mark: slot({ class: "size-2.5 rounded-xs bg-zinc-950", present: (s) => s.checked === true }),
  }),
  agent: { actions: ["setChecked", "toggle"], args: { setChecked: "boolean" } },
});

export interface CheckboxProps extends CheckboxOptions, Omit<HostProps, keyof CheckboxOptions> {
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Accessible description read after the label. */
  description?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Child UI elements rendered inside this control. */
  children?: any;
}

/** Accessible checkbox control with keyboard and pointer toggling. */
export function Checkbox(props: CheckboxProps): UiChild {
  return (
    <CheckboxPrimitive.Root {...props}>
      {typeof props.children === "string" ? <Text>{props.children}</Text> : props.children}
      <CheckboxPrimitive.Indicator>
        <CheckboxPrimitive.Dash />
        <CheckboxPrimitive.Mark />
      </CheckboxPrimitive.Indicator>
    </CheckboxPrimitive.Root>
  );
}
