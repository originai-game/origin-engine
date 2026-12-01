import { For, Icon, Portal, Scroll, Show, Text, createChange, createPopup, definePrimitive, type ChangeDetails, type UiChild } from "@origingame/engine/ui";
import { popupBounds } from "./popup-bounds";

export interface SelectOption {
  value: string;
  label: string;
  disabled?: boolean | undefined;
}

export interface SelectOptions {
  /** The chosen option's value. Given, the game owns it: a pick reports `onValueChange`. Left out, the select keeps its own, from `defaultValue`. */
  value?: string | undefined;
  defaultValue?: string | undefined;
  options: readonly SelectOption[];
  /** Its list is shown. Given, the game owns it: a press on the trigger reports `onOpenChange`, a pick, a press outside or `back` closes it. */
  open?: boolean | undefined;
  disabled?: boolean | undefined;
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
  onOpenChange?: ((open: boolean, details: ChangeDetails) => void) | undefined;
}

/**
 * The select's primitive (ui-sdk's `selectPrimitive`): `Root` (the box the
 * list anchors in), `Trigger` (role combobox: a press opens the list, the
 * left and right arrows step the value while closed), `Outside` (takes a
 * press outside the open list and closes it), `List` (role listbox,
 * anchored under the trigger, kept inside the screen, modal while open)
 * and `Option` (keyed by `value`: a press picks it and closes the list;
 * the chosen one takes the focus when it opens), on `createPopup`.
 */
export const SelectPrimitive = definePrimitive({
  name: "Select",
  options: { value: "string", defaultValue: "string", options: "list", open: "boolean", disabled: "boolean", onValueChange: "callback", onOpenChange: "callback" },
  state: (o: SelectOptions) => ({ value: o.value ?? o.defaultValue ?? o.options[0]?.value ?? "", open: o.open === true, disabled: o.disabled === true }),
  sync: (o) => ({ disabled: o.disabled === true, ...(o.value === undefined ? {} : { value: o.value }), ...(o.open === undefined ? {} : { open: o.open }) }),
  api: (ctx) => {
    const change = createChange(ctx);
    const live = () => ctx.options().options.filter((o) => !o.disabled);
    const popup = createPopup({
      id: ctx.id,
      open: () => ctx.store().open,
      setOpen: (open, why) => (!open || !ctx.store.peek().disabled) && change("open", open, why),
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
      pick,
      step,
      chosen: () => ctx.options().options.find((o) => o.value === ctx.store().value),
      items: () => live().map((o) => ({ value: o.value, label: o.label })),
    };
  },
  slots: (slot) => ({
    root: slot({ class: "relative h-fit @Layout.text" }),
    trigger: slot({
      role: "combobox",
      focus: "self",
      keys: ["ArrowLeft", "ArrowRight"],
      attrs: (s, p) => ({ valueText: p.api.chosen()?.label ?? "", disabled: s.disabled }),
      use: (api) => [api.popup.trigger],
      on: {
        key: (e, c) => {
          if (c.state.open || c.state.disabled) return;
          if (e.key === "ArrowRight") c.api.step(1, { reason: "list-navigation", event: e });
          else if (e.key === "ArrowLeft") c.api.step(-1, { reason: "list-navigation", event: e });
        },
      },
    }),
    outside: slot({ present: (s) => s.open, use: (api) => [api.popup.outside] }),
    list: slot({ role: "listbox", class: "@Layout.pane z-40 w-pane-xs overflow-hidden", present: (s) => s.open, use: (api) => [api.popup.content, api.bounds] }),
    option: slot<{ value: string; disabled?: boolean | undefined }>({
      role: "option",
      focus: "roving",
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
 * One value picked from a list (NSH base's `Select`), the
 * `SelectPrimitive` dressed by the pack: the trigger (`Select.trigger`,
 * `aria-expanded:` while open), the list (`Select.list`), scrollable when
 * long, and each option (`Select.option`, `selected:` for the chosen one).
 */
export function Select(props: SelectProps): UiChild {
  const inst = SelectPrimitive.use(() => props);
  return inst.part("root", {
    class: props.class,
    children: [
      inst.part("trigger", {
        class: "w-full focus-visible:@Focus.ring",
        label: props.label,
        children: [
          <Text class="@Layout.text truncate">{() => inst.api.chosen()?.label ?? ""}</Text>,
          <Icon name="chevronDown" class="size-icon-sm @Layout.content" />,
        ],
      }),
      <Portal layer="popover">{() => [inst.part("outside"),
      inst.part("list", {
        label: props.label,
        children: (
          <Scroll>
            <For each={props.options} key={(o) => o.value}>
              {(o) =>
                inst.part("option", {
                  value: o().value,
                  disabled: o().disabled,
                  label: o().label,
                  children: [
                    <Text class="@Layout.viewport truncate">{o().label}</Text>,
                    <Show when={inst.state().value === o().value}>
                      <Icon name="check" class="size-icon-sm @Layout.content" />
                    </Show>,
                  ],
                })
              }
            </For>
          </Scroll>
        ),
      })]}</Portal>,
    ],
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
  open: { value: "high", options: QUALITY, open: true, label: "Quality", onValueChange: change, onOpenChange: change },
};
