import { For, Icon, Portal, Scroll, Show, Text, View, createChange, createPopup, definePrimitive, t, type ChangeDetails, type UiChild } from "@origingame/engine/ui";
import { popupBounds } from "./popup-bounds";
import "./select.en.strings.ts";

export interface SelectOption {
  /** Current controlled value. */
  value: string;
  /** Accessible label read by screen readers and probes. */
  label: string;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
}

export interface SelectOptions {
  /** Current controlled value. */
  value?: string | undefined;
  defaultValue?: string | undefined;
  options: readonly SelectOption[];
  /** Placeholder hint displayed when the field is empty. */
  placeholder?: string | undefined;
  open?: boolean | undefined;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  invalid?: boolean | undefined;
  error?: string | undefined;
  matchTriggerWidth?: boolean | undefined;
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
  onOpenChange?: ((open: boolean, details: ChangeDetails) => void) | undefined;
}

const SelectPrimitive = definePrimitive({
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
    root: slot({ class: "relative flex-col gap-1 h-fit min-w-0 shrink" }),
    trigger: slot({
      role: "combobox",
      focus: "self",
      keys: ["ArrowLeft", "ArrowRight"],
      class: "group/select flex-row items-center gap-2 min-h-10 px-2.5 rounded-md bg-zinc-900/85 border border-white/15 surface-rim shadow-plate text-zinc-100 hover:border-white/30 disabled:opacity-40 aria-invalid:border-red-400 focus-visible:outline-2 focus-visible:outline-white/75 transition duration-100",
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
      class: "flex-none p-1 text-zinc-400 hover:text-zinc-100 disabled:opacity-30",
      attrs: (s, p) => ({ label: p.key === "previous" ? t("control.select.previous") : t("control.select.next"), disabled: s.disabled || p.api.items().length < 2, haptic: "tick" }),
      press: (e, c) => { c.api.step(c.key === "previous" ? -1 : 1, { reason: "item-press", event: e }); },
    }),
    value: slot({ class: "flex-1 min-w-0 items-center justify-center" }),
    outside: slot({ class: "absolute inset-0 pointer-events-auto", present: (s) => s.open, use: (api) => [api.popup.outside] }),
    list: slot({
      role: "listbox",
      class: "flex-initial min-w-0 min-h-0 z-40 rounded-md backdrop-blur-md backdrop-saturate-150 bg-zinc-950/92 border border-white/15 surface-rim shadow-overlay overflow-hidden p-1 pointer-events-auto transition duration-150 ease-out starting:opacity-0 starting:scale-95 exit:opacity-0 exit:scale-95",
      present: (s) => s.open,
      use: (api) => [api.popup.content, api.bounds],
    }),
    option: slot<{ value: string; disabled?: boolean | undefined }>({
      role: "option",
      focus: "roving",
      class: "flex-row items-center gap-2 px-3 py-2 rounded text-sm text-zinc-200 hover:bg-white/10 selected:bg-white/12 selected:text-zinc-50 disabled:opacity-35 focus-visible:bg-white/10 transition duration-100",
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
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
}

/** Accessible dropdown selection control with keyboard navigation and popup bounds clamping. */
export function Select(props: SelectProps): UiChild {
  const inst = SelectPrimitive.use(() => props);
  const chosenLabel = () => inst.api.chosen()?.label;
  return inst.part("root", {
    id: props.id,
    class: props.class,
    get children() {
      return [
        inst.part("trigger", {
          class: "w-full",
          label: props.label,
          description: props.error,
          get children() {
            return [
              inst.part("arrow", { value: "previous", children: <Icon name="chevronLeft" class="size-4 rtl:-scale-x-100" /> }),
              inst.part("value", {
                children: (
                  <Text class={`truncate text-sm font-medium ${chosenLabel() === undefined ? "text-zinc-400" : "text-zinc-100"}`}>
                    {chosenLabel() ?? props.placeholder ?? ""}
                  </Text>
                ),
              }),
              inst.part("arrow", { value: "next", children: <Icon name="chevronRight" class="size-4 rtl:-scale-x-100" /> }),
            ];
          },
        }),
        <Show when={(props.error ?? "") !== ""}>
          <Text class="text-xs text-red-400" role="alert">{props.error}</Text>
        </Show>,
        <Show when={inst.state().open}>
          <Portal layer="popover">
            {() => [
              inst.part("outside"),
              inst.part("list", {
                label: props.label,
                get children() {
                  return (
                    <Scroll>
                      <For each={props.options} key={(o) => o.value}>
                        {(o) =>
                          inst.part("option", {
                            value: o().value,
                            disabled: o().disabled,
                            label: o().label,
                            get children() {
                              return [
                                <Text class="flex-1 min-w-0 truncate">{o().label}</Text>,
                                <Show when={inst.state().value === o().value}>
                                  <Icon name="check" class="size-3.5 text-zinc-100 shrink-0" />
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
