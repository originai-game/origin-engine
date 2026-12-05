import { For, Icon, Text, View, createChange, definePrimitive, t, type ChangeDetails, type UiChild } from "@origingame/engine/ui";
import "./option-cycle.en.strings.ts";

export interface OptionCycleOption {
  /** Its value, which `value` and `onValueChange` name; unique among the options. */
  value: string;
  /** Its words, shown while it is chosen (High). */
  label: string;
  /** What this option does, on a line under the value while it is chosen (Shadows at full range, 30 fps cap). */
  detail?: string | undefined;
}

export interface OptionCycleOptions {
  /** The chosen option's value. Given, the game owns it: an arrow, a key or a confirm reports the next one with `onValueChange`. Left out, it keeps its own, from `defaultValue`. */
  value?: string | undefined;
  /** Its first choice when it keeps its own (no `value`). Default the first option's value; a value no option has shows the first. */
  defaultValue?: string | undefined;
  /** The options, in the order the arrows step through them (wrapping at the ends); fewer than two cannot be stepped. */
  options: readonly OptionCycleOption[];
  /** It cannot be stepped or focused, and its arrows grey. Default false. */
  disabled?: boolean | undefined;
  /** The player stepped to another option: its value, and why (a step, a press, an arrow press). */
  onValueChange?: ((value: string, details: ChangeDetails) => void) | undefined;
}

/** Up to this many options show a pip each under the value. */
const MAX_PIPS = 12;

/**
 * The option cycle's primitive: `Frame` (role spinbutton, one Tab stop:
 * Left and Right, the d-pad's too, step back and forward, wrapping; a
 * press or `confirm` steps forward), `Arrow` (keyed `previous` / `next`:
 * pointer targets, not stops), `Value` (the chosen option's words) and,
 * for up to twelve options, `Pips` with a `Pip` per option (`on` the
 * chosen one). `Detail` is the chosen option's line, when it has one.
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
      class: "@Layout.text group/cycle flex-row items-center min-w-6xl max-w-full focus-visible:@Focus.ring",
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
    detail: slot({ render: "text", class: "@Layout.text max-w-full", present: (_s, p) => (p.api.chosen()?.detail ?? "") !== "" }),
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
 * Lets the player step through a few named choices for one setting (‹ HIGH ›, a difficulty), holding the chosen option's value; Left and Right step, wrapping.
 * A console game's value picker and the built-in default for a setting
 * with a few named values, `‹ HIGH ›` (the `OptionCyclePrimitive`): the
 * chosen option in big display words between two arrow plates, stepped
 * by the arrows, Left and Right (the d-pad's too) and `confirm`, wrapping
 * at the ends; a bar pip per option under it (twelve or fewer) and the
 * chosen option's `detail`. The value pops as it changes. The pack
 * dresses it (`OptionCycle.frame`, `.arrow`, `.value`, `.detail`, `.pips`,
 * `.pip`, `.pip.on`).
 *
 * Also known as: option selector, carousel picker, spinner, arrow selector, left right selector, setting cycler, value switcher.
 */
export function OptionCycle(props: OptionCycleProps): UiChild {
  const inst = OptionCyclePrimitive.use(() => props);
  return inst.part("frame", {
    id: props.id,
    label: props.label,
    class: props.class,
    children: [
      inst.part("arrow", { value: "previous", children: <Icon class="size-icon-lg rtl:-scale-x-100" name="chevronLeft" /> }),
      <View class="@Layout.fill flex-col items-center gap-y-1 min-w-0 py-1">
        {inst.part("value", {
          children: <Text class="truncate" cue="pop" cueKey={inst.api.chosen()?.value ?? ""}>{inst.api.chosen()?.label ?? ""}</Text>,
        })}
        {inst.part("detail", { children: inst.api.chosen()?.detail ?? "" })}
        {inst.part("pips", {
          children: <For each={inst.api.pips()}>{(i) => inst.part("pip", { value: String(i()) })}</For>,
        })}
      </View>,
      inst.part("arrow", { value: "next", children: <Icon class="size-icon-lg rtl:-scale-x-100" name="chevronRight" /> }),
    ],
  });
}

const change = () => {};

const QUALITY = [
  { value: "low", label: "Low", detail: "Best for handhelds and older laptops" },
  { value: "medium", label: "Medium", detail: "Balanced: 60 fps on most cards" },
  { value: "high", label: "High", detail: "Soft shadows and full draw distance" },
  { value: "ultra", label: "Ultra", detail: "Ray-traced reflections; needs a strong GPU" },
];

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<OptionCycleProps>> = {
  default: { label: "Graphics quality", options: QUALITY, value: "high", onValueChange: change, class: "w-pane-sm" },
  difficulty: {
    label: "Difficulty",
    options: [
      { value: "story", label: "Story" },
      { value: "normal", label: "Normal" },
      { value: "veteran", label: "Veteran" },
      { value: "nightmare", label: "Nightmare" },
    ],
    value: "veteran",
    onValueChange: change,
    class: "w-pane-sm",
  },
  disabled: { label: "Graphics quality", options: QUALITY, value: "medium", disabled: true, onValueChange: change, class: "w-pane-sm" },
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
      { value: "pl", label: "Polski" },
      { value: "ru", label: "Русский" },
      { value: "tr", label: "Türkçe" },
      { value: "ar", label: "العربية" },
    ],
    value: "pt",
    onValueChange: change,
    class: "w-pane-sm",
  },
};
