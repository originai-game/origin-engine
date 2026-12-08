import { Show, Text, View, createChange, createToggle, definePrimitive, t, type ChangeDetails, type HostProps, type UiChild } from "@origingame/engine/ui";
import "./switch.en.strings.ts";

export interface SwitchOptions {
  checked?: boolean | undefined;
  defaultChecked?: boolean | undefined;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  readOnly?: boolean | undefined;
  onCheckedChange?: ((checked: boolean, details: ChangeDetails) => void) | undefined;
}

const SwitchPrimitive = definePrimitive({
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
      class: "flex-none group/switch flex-row items-center justify-between gap-6 min-h-10 py-1.5 px-3 rounded-md text-base font-medium text-zinc-100 hover:bg-white/5 disabled:opacity-40 focus-visible:outline-2 focus-visible:outline-white/75 transition duration-100",
      attrs: () => ({ haptic: "tick" }),
      use: (api) => [api.control],
    }),
    track: slot({
      class: "relative flex-row items-center w-11 h-6 p-0.5 rounded-full bg-black/60 border border-white/15 shadow-sunk checked:bg-white/85 checked:border-white/60 transition duration-150 shrink-0",
      attrs: (s) => ({ checked: s.checked, disabled: s.disabled, hidden: true }),
    }),
    range: slot({ class: "flex-1", attrs: (s) => ({ checked: s.checked }) }),
    thumb: slot({
      class: "size-5 rounded-full bg-zinc-100 checked:bg-zinc-950 surface-rim shadow-raise transition-layout duration-150 ease-out checked:order-last",
      attrs: (s) => ({ checked: s.checked, disabled: s.disabled }),
    }),
  }),
  agent: { actions: ["setChecked", "toggle"], args: { setChecked: "boolean" } },
});

export interface SwitchProps extends SwitchOptions, Omit<HostProps, keyof SwitchOptions> {
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Accessible description read after the label. */
  description?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Text label displayed when the switch is on. */
  onLabel?: string | undefined;
  /** Text label displayed when the switch is off. */
  offLabel?: string | undefined;
  /** Child UI elements rendered inside this control. */
  children?: any;
}

/** Accessible binary toggle switch control. */
export function Switch(props: SwitchProps): UiChild {
  const inst = SwitchPrimitive.use(() => props);
  const word = () => (inst.state().checked ? (props.onLabel ?? t("control.switch.on")) : (props.offLabel ?? t("control.switch.off")));
  const showWord = () => props.onLabel !== undefined || props.offLabel !== undefined;
  return inst.part("root", {
    id: props.id,
    label: props.label,
    description: props.description,
    class: props.class,
    get children() {
      const ch = props.children;
      return [
        typeof ch === "string" ? <Text class="text-trim">{ch}</Text> : ch,
        <View class="flex-row items-center gap-2 shrink-0">
          <Show when={showWord()}>
            <Text class="text-xs font-medium text-zinc-400 text-trim" hidden>{word()}</Text>
          </Show>
          {inst.part("track", {
            children: [
              inst.part("thumb"),
              inst.part("range"),
            ],
          })}
        </View>,
      ];
    },
  });
}
