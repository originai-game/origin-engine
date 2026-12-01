import { For, Icon, Portal, Scroll, Show, Text, View, createChange, createPopup, definePrimitive, packClass, type ChangeDetails, type UiChild } from "@origingame/engine/ui";
import { popupBounds } from "./popup-bounds";

export interface SelectOption {
  value: string;
  label: string;
  disabled?: boolean | undefined;
}

export type SelectSize = "sm" | "md" | "lg";

const TRIGGER_SIZE: Record<SelectSize, string> = {
  sm: "min-h-control-sm px-2.5 py-xs text-sm",
  md: "min-h-control px-3 py-xs text-base",
  lg: "min-h-control-lg px-3.5 py-sm text-lg",
};

export interface SelectOptions {
  /** The chosen option's value. Given, the game owns it: a pick reports `onValueChange`. Left out, the select keeps its own, from `defaultValue`. */
  value?: string | undefined;
  defaultValue?: string | undefined;
  options: readonly SelectOption[];
  /** Shown in muted ink when no option is selected. */
  placeholder?: string | undefined;
  /** Its list is shown. Given, the game owns it: a press on the trigger reports `onOpenChange`, a pick, a press outside or `back` closes it. */
  open?: boolean | undefined;
  disabled?: boolean | undefined;
  /** Marks the select invalid (sets `aria-invalid`). */
  invalid?: boolean | undefined;
  /** Error message shown below the select (also marks invalid). */
  error?: string | undefined;
  /** Match dropdown width to the trigger width (default true). */
  matchTriggerWidth?: boolean | undefined;
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
  onOpenChange?: ((open: boolean, details: ChangeDetails) => void) | undefined;
}

/**
 * The select's primitive (ui-sdk's `selectPrimitive`): `Root`, `Trigger`
 * (role combobox), `Outside`, `List` (role listbox, auto-flipping and matching
 * trigger width via `createPopup`), and `Option`.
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
    const pick = (value: string, why = {}) => change("value", value, why);
    const step = (by: number, why = {}) => {
      const list = live();
      if (!list.length) return false;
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
  /** Control height & text scale (`sm`, `md` default, or `lg`). */
  size?: SelectSize | undefined;
  /** Classes after the wrapper's own, on its root. Restyle the trigger through Select.trigger. */
  class?: string | undefined;
}

/**
 * One value picked from a list (NSH base's `Select`): matches trigger width,
 * rotates chevron when expanded, supports `placeholder`/`invalid`/`error`/`size`,
 * and mounts its popover `<Portal>` only while open.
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
          class: `w-full focus-visible:@Focus.ring ${TRIGGER_SIZE[props.size ?? "md"]}`,
          label: props.label,
          description: props.error,
          get children() {
            return [
              <Show
                when={chosenLabel() !== undefined}
                fallback={<Text class="@Layout.text truncate text-fg-muted">{props.placeholder ?? ""}</Text>}
              >
                <Text class="@Layout.text truncate">{() => chosenLabel() ?? ""}</Text>
              </Show>,
              <Icon name="chevronDown" class="size-icon-sm @Layout.content transition-transform duration-instant group-aria-expanded/select:rotate-180" />,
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
                                  <Icon name="check" class="size-icon-sm text-accent animate-pop @Layout.content" />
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

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<SelectProps>> = {
  closed: { value: "high", options: QUALITY, label: "Quality", onValueChange: change, onOpenChange: change },
  placeholder: { value: "", placeholder: "Select quality…", options: QUALITY, label: "Quality", onValueChange: change, onOpenChange: change },
  invalid: { value: "", placeholder: "Select quality…", error: "Choose a preset.", options: QUALITY, label: "Quality", onValueChange: change, onOpenChange: change },
  open: { value: "high", options: QUALITY, open: true, label: "Quality", onValueChange: change, onOpenChange: change },
};
