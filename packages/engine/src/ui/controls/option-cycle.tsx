import { For, Icon, Text, View, createChange, definePrimitive, t, type ChangeDetails, type UiChild } from "@origingame/engine/ui";
import "./option-cycle.en.strings.ts";

export interface OptionCycleOption {
  value: string;
  label: string;
}

export interface OptionCycleOptions {
  /** The chosen option's value. Given, the game owns it: an arrow, a key or a confirm reports the next one with `onValueChange`. Left out, it keeps its own, from `defaultValue`. */
  value?: string | undefined;
  defaultValue?: string | undefined;
  /** The options, in the order the arrows step through them (wrapping at the ends). */
  options: readonly OptionCycleOption[];
  disabled?: boolean | undefined;
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
}

/** Up to this many options show a pip each under the value. */
const MAX_PIPS = 8;

/**
 * The option cycle's primitive: `Frame` (role spinbutton, one Tab stop:
 * Left and Right, the d-pad's too, step back and forward, wrapping; a
 * press or `confirm` steps forward), `Arrow` (keyed `previous` / `next`:
 * pointer targets, not stops), `Value` (the chosen option's words) and,
 * for up to eight options, `Pips` with a `Pip` per option (`on` the
 * chosen one).
 */
export const OptionCyclePrimitive = definePrimitive({
  name: "OptionCycle",
  options: { value: "string", defaultValue: "string", options: "list", disabled: "boolean", onValueChange: "callback" },
  state: (o: OptionCycleOptions) => ({ value: o.value ?? o.defaultValue ?? o.options[0]?.value ?? "", disabled: o.disabled === true }),
  sync: (o) => ({ disabled: o.disabled === true, ...(o.value === undefined ? {} : { value: o.value }) }),
  api: (ctx) => {
    const change = createChange(ctx);
    const list = () => ctx.options().options;
    const index = () => Math.max(0, list().findIndex((o) => o.value === ctx.store().value));
    const step = (by: number, why = {}) => {
      const all = list();
      if (ctx.store.peek().disabled || all.length < 2) return false;
      const at = Math.max(0, all.findIndex((o) => o.value === ctx.store.peek().value));
      return change("value", all[(at + by + all.length) % all.length]!.value, why);
    };
    return {
      index,
      chosen: () => list()[index()],
      stuck: () => ctx.store().disabled || list().length < 2,
      pips: () => (list().length > 1 && list().length <= MAX_PIPS ? list().map((_, i) => i) : []),
      next: (why = {}) => step(1, why),
      previous: (why = {}) => step(-1, why),
      select: (value: string) => !ctx.store.peek().disabled && list().some((o) => o.value === value) && change("value", value, { reason: "imperative" }),
      items: () => list().map((o) => ({ value: o.value, label: o.label })),
    };
  },
  slots: (slot) => ({
    frame: slot({
      role: "spinbutton",
      focus: "self",
      keys: ["ArrowLeft", "ArrowRight"],
      class: "@Layout.text group/cycle flex-row items-center min-w-3xl max-w-full focus-visible:@Focus.ring",
      attrs: (s, p) => ({
        disabled: s.disabled,
        valueNow: p.api.index(),
        valueMin: 0,
        valueMax: Math.max(0, p.api.items().length - 1),
        valueText: p.api.chosen()?.label ?? "",
        haptic: "tick",
      }),
      on: {
        key: (e, c) => {
          const by = e.key === "ArrowLeft" ? -1 : e.key === "ArrowRight" ? 1 : 0;
          if (by === 0) return;
          if (by < 0) c.api.previous({ reason: "step", event: e });
          else c.api.next({ reason: "step", event: e });
          return false;
        },
      },
      press: (e, c) => {
        c.api.next({ reason: "press", event: e });
      },
    }),
    arrow: slot<{ value: "previous" | "next" }>({
      role: "button",
      focus: { none: "the frame is the stop: Left and Right step it" },
      class: "@Layout.content",
      attrs: (_s, p) => ({
        label: p.key === "previous" ? t("control.optionCycle.previous") : t("control.optionCycle.next"),
        disabled: p.api.stuck(),
        haptic: "tick",
      }),
      press: (e, c) => {
        if (c.key === "previous") c.api.previous({ reason: "item-press", event: e });
        else c.api.next({ reason: "item-press", event: e });
      },
    }),
    value: slot({ class: "@Layout.text max-w-full items-center" }),
    pips: slot({ present: (_s, p) => p.api.pips().length > 0 }),
    pip: slot<{ value: string }>({
      variant: (_s, p) => (Number(p.key) === p.api.index() ? "on" : undefined),
      variants: ["on"],
    }),
  }),
  agent: { actions: ["next", "previous", "select"], closed: true, items: (api) => api.items() },
});

export interface OptionCycleProps extends OptionCycleOptions {
  /** A stable id: the probe's `#id`, and with no `value` its own choice is checkpointed. */
  id?: string | undefined;
  /** What a screen reader calls it ("Quality"). */
  label?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
}

/**
 * A console game's value picker, `‹ High ›` (the `OptionCyclePrimitive`):
 * the chosen option between two arrows, stepped by the arrows, Left and
 * Right (the d-pad's too) and `confirm`, wrapping at the ends, with a pip
 * per option under it when there are at most eight. The pack dresses it
 * (`OptionCycle.frame`, `.arrow`, `.value`, `.pips`, `.pip`, `.pip.on`).
 */
export function OptionCycle(props: OptionCycleProps): UiChild {
  const inst = OptionCyclePrimitive.use(() => props);
  return inst.part("frame", {
    id: props.id,
    label: props.label,
    class: props.class,
    children: [
      inst.part("arrow", { value: "previous", children: <Icon class="size-icon-sm rtl:-scale-x-100" name="chevronLeft" /> }),
      <View class="@Layout.fill flex-col items-center gap-y-0.5 min-w-0">
        {inst.part("value", { children: <Text class="truncate">{inst.api.chosen()?.label ?? ""}</Text> })}
        {inst.part("pips", {
          children: <For each={inst.api.pips()}>{(i) => inst.part("pip", { value: String(i()) })}</For>,
        })}
      </View>,
      inst.part("arrow", { value: "next", children: <Icon class="size-icon-sm rtl:-scale-x-100" name="chevronRight" /> }),
    ],
  });
}

const change = () => {};

const QUALITY = [
  { value: "low", label: "Low" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High" },
  { value: "ultra", label: "Ultra" },
];

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<OptionCycleProps>> = {
  default: { label: "Quality", options: QUALITY, value: "high", onValueChange: change, class: "w-pane-xs" },
  disabled: { label: "Quality", options: QUALITY, value: "medium", disabled: true, onValueChange: change, class: "w-pane-xs" },
  "long label": {
    label: "Language",
    options: [
      { value: "en", label: "English (United Kingdom)" },
      { value: "zh", label: "中文（简体）" },
      { value: "pt", label: "Português do Brasil" },
      { value: "de", label: "Deutsch" },
      { value: "ja", label: "日本語" },
      { value: "ko", label: "한국어" },
      { value: "fr", label: "Français (Canada)" },
      { value: "es", label: "Español (Latinoamérica)" },
      { value: "it", label: "Italiano" },
    ],
    value: "pt",
    onValueChange: change,
    class: "w-pane-xs",
  },
};
