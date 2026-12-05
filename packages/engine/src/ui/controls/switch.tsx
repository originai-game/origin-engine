import { Text, createChange, createToggle, definePrimitive, packClass, t, type ChangeDetails, type HostProps, type UiChild } from "@origingame/engine/ui";
import "./switch.en.strings.ts";

export interface SwitchOptions {
  /** On or off. Given, the game owns it: a press reports the next value with `onCheckedChange`, and the switch shows what the game passes back. Left out, the switch keeps its own, from `defaultChecked`. */
  checked?: boolean | undefined;
  /** Its first value when the switch keeps its own (no `checked`). Default false. */
  defaultChecked?: boolean | undefined;
  /** It cannot be used: presses and the focus pass it by, and `disabled:` styles apply. Default false. */
  disabled?: boolean | undefined;
  /** It shows its value and takes the focus, but a press does not change it. Default false. */
  readOnly?: boolean | undefined;
  /** A press asks for the other value: the value it asks for, and why. Not called while disabled or read only. */
  onCheckedChange?: ((checked: boolean, details: ChangeDetails) => void) | undefined;
}

/**
 * The switch's primitive (ui-sdk's `switchPrimitive`): `Root` (role
 * switch, the press target), `Track` (the socket), `Range` (the mark in
 * the socket's free end, gold while on) and `Thumb` (the lever plate that
 * slides along it), built on
 * `createToggle`.
 * Compose a switch of another shape from it; `Switch` is the built-in.
 */
export const SwitchPrimitive = definePrimitive({
  name: "Switch",
  options: { checked: "boolean", defaultChecked: "boolean", disabled: "boolean", readOnly: "boolean", onCheckedChange: "callback" },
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
      class: "@Layout.content focus-visible:@Focus.ring group/switch flex-row items-center justify-between gap-6 min-h-control-lg py-xs px-3 -mx-3 text-lg font-semibold transition duration-instant",
      attrs: () => ({ haptic: "tick" }),
      use: (api) => [api.control],
    }),
    track: slot({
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
  /** What it does, read by a screen reader after its name. */
  description?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
  /** The words on the lever while on (default ON, in the player's language). */
  onLabel?: string | undefined;
  /** The words on the lever while off (default OFF, in the player's language). */
  offLabel?: string | undefined;
  /** The label before the track. */
  children?: any;
}

/**
 * Lets the player turn one setting on or off at once (vibration, subtitles), holding a boolean, with its label before a lever that says ON or OFF.
 * A setting that is on or off and takes effect at once, as a game's
 * options screen draws it: a row with its label at the start and, at the
 * end, a recessed socket whose lever plate says the state (OFF in steel at
 * the start, ON in gold at the end, a gold mark set in the end it leaves)
 * and slides across on a press; the row takes the selection bar
 * (`Switch.root`, `.track`, `.range`, `.thumb`, `.state`).
 *
 * Also known as: toggle switch, on off switch, setting toggle, lever, flip switch.
 */
export function Switch(props: SwitchProps): UiChild {
  const inst = SwitchPrimitive.use(() => props);
  const word = () => (inst.state().checked ? (props.onLabel ?? t("control.switch.on")) : (props.offLabel ?? t("control.switch.off")));
  return inst.part("root", {
    id: props.id,
    label: props.label,
    description: props.description,
    class: props.class,
    get children() {
      return [
        props.children,
        inst.part("track", {
          children: [
            inst.part("range"),
            inst.part("thumb", { children: <Text class={packClass("Switch", "state")}>{word()}</Text> }),
          ],
        }),
      ];
    },
  });
}

const change = () => {};

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<SwitchProps>> = {
  on: { checked: true, onCheckedChange: change, class: "w-pane-sm", children: () => <Text>Controller vibration</Text> },
  off: { onCheckedChange: change, class: "w-pane-sm", children: () => <Text>Subtitles</Text> },
  custom: { checked: true, onLabel: "Hold", offLabel: "Toggle", onCheckedChange: change, class: "w-pane-sm", children: () => <Text>Sprint mode</Text> },
  disabled: { checked: true, disabled: true, onCheckedChange: change, class: "w-pane-sm", children: () => <Text>Cross-play (offline)</Text> },
};
