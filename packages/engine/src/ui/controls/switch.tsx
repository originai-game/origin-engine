import { Text, createChange, createToggle, definePrimitive, type ChangeDetails, type HostProps, type UiChild } from "@origingame/engine/ui";

export interface SwitchOptions {
  /** On or off. Given, the game owns it: a press reports the next value with `onCheckedChange`, and the switch shows what the game passes back. Left out, the switch keeps its own, from `defaultChecked`. */
  checked?: boolean | undefined;
  defaultChecked?: boolean | undefined;
  disabled?: boolean | undefined;
  readOnly?: boolean | undefined;
  onCheckedChange?: ((checked: boolean, details: ChangeDetails) => void) | undefined;
}

/**
 * The switch's primitive (ui-sdk's `switchPrimitive`): `Root` (role
 * switch, the press target), `Track`, `Range` and `Thumb`, built on `createToggle`.
 * Compose a switch of another shape from it; `Switch` is the built-in.
 */
export const SwitchPrimitive = definePrimitive({
  name: "Switch",
  options: { checked: "boolean", defaultChecked: "boolean", readOnly: "boolean", onCheckedChange: "callback" },
  state: (o: SwitchOptions) => ({ checked: o.checked ?? o.defaultChecked ?? false, disabled: o.disabled === true, readOnly: o.readOnly === true }),
  sync: (o) => ({ disabled: o.disabled === true, readOnly: o.readOnly === true, ...(o.checked === undefined ? {} : { checked: o.checked }) }),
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
      role: "switch",
      focus: "self",
      class: "@Layout.content focus-visible:@Focus.ring group/switch flex-row items-center justify-between gap-3 min-h-control py-xs px-2 -mx-2 rounded-control transition duration-instant disabled:text-fg-subtle",
      attrs: () => ({ haptic: "tick" }),
      use: (api) => [api.control],
    }),
    track: slot({
      class: "checked:shadow-glow checked:shadow-accent/35",
      attrs: (s) => ({ checked: s.checked, disabled: s.disabled, hidden: true }),
    }),
    range: slot({ attrs: (s) => ({ checked: s.checked }) }),
    thumb: slot({
      class: "group-hover/switch:scale-105",
      attrs: (s) => ({ checked: s.checked, disabled: s.disabled }),
    }),
  }),
  agent: { actions: ["setChecked", "toggle"], args: { setChecked: "boolean" } },
});

export interface SwitchProps extends SwitchOptions, Omit<HostProps, keyof SwitchOptions> {
  /** A stable id: the probe's `#id`, and with no `checked` its own value is checkpointed. */
  id?: string | undefined;
  /** What a screen reader calls it when its children have no text that says it. */
  label?: string | undefined;
  description?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
  /** The label before the track. */
  children?: any;
}

/**
 * A setting that is on or off and takes effect at once (NSH base's
 * `Switch`), aligned cleanly with `Checkbox` and `Radio` (`px-2 -mx-2`),
 * dimming its label on `disabled`.
 */
export function Switch(props: SwitchProps): UiChild {
  return (
    <SwitchPrimitive.Root {...props}>
      {props.children}
      <SwitchPrimitive.Track>
        <SwitchPrimitive.Range />
        <SwitchPrimitive.Thumb />
      </SwitchPrimitive.Track>
    </SwitchPrimitive.Root>
  );
}

const change = () => {};

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<SwitchProps>> = {
  off: { onCheckedChange: change, children: () => <Text>Music</Text> },
  on: { checked: true, onCheckedChange: change, children: () => <Text>Sound effects</Text> },
  disabled: { checked: true, disabled: true, onCheckedChange: change, children: () => <Text>Cross-play</Text> },
};
