import { For, Icon, Portal, Scroll, Show, Text, createChange, createPopup, definePrimitive, packClass, t, type ChangeDetails, type UiChild } from "@origingame/engine/ui";
import { popupBounds } from "./popup-bounds";
import "./select.en.strings.ts";

export interface SelectOption {
  /** Its value, which `value` and `onValueChange` name; unique among the options. */
  value: string;
  /** Its words, in the list and on the trigger while chosen. */
  label: string;
  /** It cannot be picked, and Left and Right step past it. Default false. */
  disabled?: boolean | undefined;
}

export interface SelectOptions {
  /** The chosen option's value. Given, the game owns it: a pick reports `onValueChange`. Left out, the select keeps its own, from `defaultValue`. */
  value?: string | undefined;
  /** Its first choice when it keeps its own (no `value`). Default none with a `placeholder`, else the first option. */
  defaultValue?: string | undefined;
  /** The options, in list order. */
  options: readonly SelectOption[];
  /** Shown in muted ink when no option is selected. */
  placeholder?: string | undefined;
  /** Its list is shown. Given, the game owns it: a press on the trigger reports `onOpenChange`, a pick, a press outside or `back` closes it. Left out, the select keeps its own, starting closed. */
  open?: boolean | undefined;
  /** It cannot be opened, stepped or focused, and `disabled:` styles apply. Default false. */
  disabled?: boolean | undefined;
  /** Marks the select invalid (sets `aria-invalid`). */
  invalid?: boolean | undefined;
  /** Error message shown below the select (also marks invalid); empty: none. */
  error?: string | undefined;
  /** Match dropdown width to the trigger width (default true). */
  matchTriggerWidth?: boolean | undefined;
  /** The player picked an option from the list, or stepped to one with Left, Right or an arrow: its value, and why. */
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
  /** The list asks to open or close: the next value, and why (a trigger press, a pick, a press outside, `back`). */
  onOpenChange?: ((open: boolean, details: ChangeDetails) => void) | undefined;
}

/**
 * The select's primitive (ui-sdk's `selectPrimitive`): `Root`, `Trigger`
 * (role combobox, one Tab stop: Left and Right step the value, a press or
 * `confirm` opens the list), `Arrow` (keyed `previous` / `next`: pointer
 * targets that step it without opening the list), `Value`, `Outside`,
 * `List` (role listbox, flipping and matching the trigger's width through
 * `createPopup`) and `Option`.
 */
export const SelectPrimitive = definePrimitive({
  name: "Select",
  options: { value: "string", defaultValue: "string", options: "list", placeholder: "string", open: "boolean", disabled: "boolean", invalid: "boolean", error: "string", matchTriggerWidth: "boolean", onValueChange: "callback", onOpenChange: "callback" },
  state: (o: SelectOptions) => ({ value: o.value ?? o.defaultValue ?? (o.placeholder ? "" : (o.options[0]?.value ?? "")), open: o.open === true, disabled: o.disabled === true }),
  sync: (o) => ({ disabled: o.disabled === true, ...(o.value === undefined ? {} : { value: o.value }), ...(o.open === undefined ? {} : { open: o.open }) }),
  api: (ctx) => {
    const change = createChange(ctx);
    const live = () => ctx.options().options.filter((o) => !o.disabled);
    const invalid = () => ctx.options().invalid === true || (ctx.options().error ?? "") !== "";
    const popup = createPopup({
      id: ctx.id,
      open: () => ctx.store().open,
      setOpen: (open, why) => (!open || !ctx.store.peek().disabled) && change("open", open, why),
      placement: () => "bottom-start",
      offset: () => 4,
      flip: () => true,
      shift: () => true,
      matchWidth: () => ctx.options().matchTriggerWidth !== false,
    });
    const pick = (value: string, why = {}) => !ctx.store.peek().disabled && change("value", value, why);
    const step = (by: number, why = {}) => {
      const list = live();
      if (ctx.store.peek().disabled || !list.length) return false;
      const at = Math.max(0, list.findIndex((o) => o.value === ctx.store.peek().value));
      return pick(list[(at + by + list.length) % list.length]!.value, why);
    };
    return {
      popup,
      bounds: popupBounds(),
      invalid,
      pick,
      step,
      chosen: () => ctx.options().options.find((o) => o.value === ctx.store().value),
      items: () => live().map((o) => ({ value: o.value, label: o.label })),
    };
  },
  slots: (slot) => ({
    root: slot({ class: "relative flex-col gap-xs h-fit @Layout.text" }),
    trigger: slot({
      role: "combobox",
      focus: "self",
      keys: ["ArrowLeft", "ArrowRight"],
      class: "group/select",
      attrs: (s, p) => ({ valueText: p.api.chosen()?.label ?? "", disabled: s.disabled, invalid: p.api.invalid() || undefined }),
      use: (api) => [api.popup.trigger],
      on: {
        key: (e, c) => {
          if (c.state.open || c.state.disabled) return;
          if (e.key === "ArrowRight") c.api.step(1, { reason: "list-navigation", event: e });
          else if (e.key === "ArrowLeft") c.api.step(-1, { reason: "list-navigation", event: e });
        },
      },
    }),
    arrow: slot<{ value: "previous" | "next" }>({
      role: "button",
      focus: { none: "the trigger is the stop: Left and Right step it" },
      class: "@Layout.content",
      attrs: (s, p) => ({ label: p.key === "previous" ? t("control.select.previous") : t("control.select.next"), disabled: s.disabled || p.api.items().length < 2, haptic: "tick" }),
      press: (e, c) => {
        c.api.step(c.key === "previous" ? -1 : 1, { reason: "item-press", event: e });
      },
    }),
    value: slot({ class: "@Layout.fill min-w-0 items-center" }),
    outside: slot({ class: "pointer-events-auto", present: (s) => s.open, use: (api) => [api.popup.outside] }),
    list: slot({ role: "listbox", class: "@Layout.pane z-40 min-w-control overflow-hidden pointer-events-auto", present: (s) => s.open, use: (api) => [api.popup.content, api.bounds] }),
    option: slot<{ value: string; disabled?: boolean | undefined }>({
      role: "option",
      focus: "roving",
      class: "focus:bg-hover focus-visible:bg-hover focus-visible:inset-ring-regular focus-visible:inset-ring-focus py-xs transition duration-instant active:scale-nudge",
      attrs: (s, p) => ({ selected: s.value === p.key, autofocus: s.value === p.key, disabled: p.props.disabled }),
      press: (e, c) => {
        c.api.pick(c.key, { reason: "item-press", event: e });
        c.api.popup.close({ reason: "item-press", event: e });
      },
    }),
  }),
  agent: { actions: ["pick", "step"], select: "pick", closed: true, items: (api) => api.items() },
});

export interface SelectProps extends SelectOptions {
  /** A stable id: the probe's `#id`, and its own value and open state are checkpointed. */
  id?: string | undefined;
  /** What screen readers call it ("Quality"). */
  label?: string | undefined;
  /** Classes after the wrapper's own, on its root. Restyle the trigger through Select.trigger. */
  class?: string | undefined;
}

/**
 * Lets the player pick one value from a list (a server region, a quality level), stepping it with arrows or opening the whole list; holds the chosen option's value.
 * One value picked from a list, as a console game draws it: a cycler, the
 * value in display words between two arrow plates that step it (Left and
 * Right, the d-pad's too); a press or `confirm` opens the whole list
 * under it, the chosen option lit, in a popover `<Portal>` mounted only
 * while open. Supports `placeholder`, `invalid` and `error`.
 *
 * Also known as: dropdown, combo box, picker, drop down list, choice list, list box.
 */
export function Select(props: SelectProps): UiChild {
  const inst = SelectPrimitive.use(() => props);
  const chosenLabel = () => inst.api.chosen()?.label;
  return inst.part("root", {
    id: props.id,
    class: props.class,
    get children() {
      return [
        inst.part("trigger", {
          class: "w-full focus-visible:@Focus.ring",
          label: props.label,
          description: props.error,
          get children() {
            return [
              inst.part("arrow", { value: "previous", children: <Icon name="chevronLeft" class="size-icon rtl:-scale-x-100" /> }),
              inst.part("value", {
                children: (
                  <Text class={`truncate ${chosenLabel() === undefined ? "text-fg-muted" : ""}`} cue="pop" cueKey={inst.state().value}>
                    {chosenLabel() ?? props.placeholder ?? ""}
                  </Text>
                ),
              }),
              inst.part("arrow", { value: "next", children: <Icon name="chevronRight" class="size-icon rtl:-scale-x-100" /> }),
            ];
          },
        }),
        <Show when={(props.error ?? "") !== ""}>
          <Text class={packClass("Field", "error")} role="alert">{props.error}</Text>
        </Show>,
        <Show when={inst.state().open}>
          <Portal layer="popover">
            {() => [
              inst.part("outside"),
              inst.part("list", {
                label: props.label,
                get children() {
                  return (
                    <Scroll class="mask-scroll-y">
                      <For each={props.options} key={(o) => o.value}>
                        {(o) =>
                          inst.part("option", {
                            value: o().value,
                            disabled: o().disabled,
                            label: o().label,
                            get children() {
                              return [
                                <Text class="@Layout.viewport truncate">{o().label}</Text>,
                                <Show when={inst.state().value === o().value}>
                                  <Icon name="check" class="size-icon text-accent animate-pop @Layout.content" />
                                </Show>,
                              ];
                            },
                          })
                        }
                      </For>
                    </Scroll>
                  );
                },
              }),
            ]}
          </Portal>
        </Show>,
      ];
    },
  });
}

const change = () => {};

const QUALITY = [
  { value: "low", label: "Low" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High" },
  { value: "ultra", label: "Ultra", disabled: true },
];

const REGIONS = [
  { value: "eu-west", label: "Europe West (24 ms)" },
  { value: "eu-north", label: "Europe North (41 ms)" },
  { value: "us-east", label: "US East (98 ms)" },
  { value: "asia", label: "Asia Pacific (212 ms)" },
  { value: "sa", label: "South America", disabled: true },
];

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<SelectProps>> = {
  closed: { value: "high", options: QUALITY, label: "Texture quality", onValueChange: change, onOpenChange: change, class: "w-pane-xs" },
  placeholder: { value: "", placeholder: "Choose a server", options: REGIONS, label: "Server region", onValueChange: change, onOpenChange: change, class: "w-pane-xs" },
  invalid: { value: "", placeholder: "Choose a server", error: "Pick a region before you queue.", options: REGIONS, label: "Server region", onValueChange: change, onOpenChange: change, class: "w-pane-xs" },
  open: { value: "eu-north", options: REGIONS, open: true, label: "Server region", onValueChange: change, onOpenChange: change, class: "w-pane-xs" },
  disabled: { value: "medium", options: QUALITY, disabled: true, label: "Texture quality", onValueChange: change, onOpenChange: change, class: "w-pane-xs" },
};
