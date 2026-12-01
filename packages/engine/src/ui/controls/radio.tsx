import { Text, createChange, createSpatialNav, createValueGroup, definePrimitive, type ChangeDetails, type HostProps, type UiChild } from "@origingame/engine/ui";

export interface RadioGroupOptions {
  /** The checked radio's value. Given, the game owns it: a press or `confirm` on a radio reports its value with `onValueChange`. Left out, the group keeps its own, from `defaultValue`. */
  value?: string | undefined;
  defaultValue?: string | undefined;
  disabled?: boolean | undefined;
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
}

/**
 * The radio group's primitive (ui-sdk's `radioGroupPrimitive`): `Root`
 * (role radiogroup, one stop of Tab at the checked radio), `Item` (one
 * radio, keyed by `value`, with `haptic: "tick"` and disabled dimming),
 * `Indicator` (propagates group `disabled` as well as item `disabled`)
 * and `Dot`.
 */
export const RadioPrimitive = definePrimitive({
  name: "Radio",
  options: { value: "string", defaultValue: "string", disabled: "boolean", onValueChange: "callback" },
  state: (o: RadioGroupOptions) => ({ value: o.value ?? o.defaultValue ?? null, disabled: o.disabled === true }),
  sync: (o) => ({ disabled: o.disabled === true, ...(o.value === undefined ? {} : { value: o.value }) }),
  api: (ctx) => {
    const change = createChange(ctx);
    return {
      nav: createSpatialNav({ oneStop: true }),
      group: createValueGroup({
        value: () => ctx.store().value,
        setValue: (v, why) => !ctx.store.peek().disabled && v !== null && change("value", v, why),
      }),
      check: (value: string) => change("value", value, { reason: "imperative" }),
    };
  },
  slots: (slot) => ({
    root: slot({ role: "radiogroup", class: "flex-col gap-1", use: (api) => [api.nav.region] }),
    item: slot<{ value: string; disabled?: boolean | undefined }>({
      role: "radio",
      focus: "roving",
      class: "@Layout.content focus-visible:@Focus.ring group/radio flex-row items-center gap-3 min-h-control py-xs px-2 -mx-2 rounded-control transition duration-instant disabled:text-fg-subtle",
      attrs: (s, p) => ({ haptic: "tick", disabled: s.disabled || p.props.disabled || undefined }),
      use: (api) => [api.group.item],
    }),
    indicator: slot<{ value: string; disabled?: boolean | undefined }>({
      class: "checked:shadow-glow checked:shadow-accent/30",
      attrs: (s, p) => ({ checked: s.value === p.key, disabled: s.disabled || p.props.disabled || undefined, hidden: true }),
    }),
    dot: slot({ class: "transition-transform duration-instant ease-out" }),
  }),
  agent: { actions: ["check"] },
});

export interface RadioGroupProps extends RadioGroupOptions, HostProps {
  /** A stable id: the probe's `#id`, and with no `value` its own choice is checkpointed. */
  id?: string | undefined;
  /** What screen readers call the set ("Difficulty"). */
  label?: string | undefined;
  /** Classes of the document that uses it: its layout (`flex-row` for a row). */
  class?: string | undefined;
  /** Its `Radio`s. */
  children?: any;
}

/**
 * A set the player picks one of (NSH base's `RadioGroup`), the
 * `RadioPrimitive`: one stop of Tab, at the checked radio.
 */
export function RadioGroup(props: RadioGroupProps): UiChild {
  return <RadioPrimitive.Root {...props} />;
}

export interface RadioProps extends HostProps {
  /** Its value, unique in its group. */
  value: string;
  disabled?: boolean | undefined;
  /** What a screen reader calls it when its children have no text that says it. */
  label?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
  /** The label after the circle. */
  children?: any;
}

/**
 * One option of a `RadioGroup` (NSH base's `Radio`): the pack draws its
 * circle (`Radio.indicator`) and the dot (`Radio.dot`).
 */
export function Radio(props: RadioProps): UiChild {
  return (
    <RadioPrimitive.Item {...props}>
      <RadioPrimitive.Indicator value={props.value} disabled={props.disabled}>
        <RadioPrimitive.Dot />
      </RadioPrimitive.Indicator>
      {props.children}
    </RadioPrimitive.Item>
  );
}

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<RadioGroupProps>> = {
  unchecked: { label: "Difficulty", children: () => <Radio value="normal"><Text>Normal</Text></Radio> },
  checked: { label: "Difficulty", defaultValue: "hard", children: () => <Radio value="hard"><Text>Hard</Text></Radio> },
  disabled: { label: "Difficulty", children: () => <Radio value="nightmare" disabled><Text>Nightmare</Text></Radio> },
};
