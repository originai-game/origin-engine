import { For, Show, Text, View, createChange, createDetails, createRange, definePrimitive, formatNumber, packClass, type ChangeDetails, type ChangeOptions, type ChangeReason, type UiChild } from "@origingame/engine/ui";

export interface SliderOptions {
  /** The value, from `min` to `max`. Given, the game owns it: a press, a drag or a key reports the next one with `onValueChange`. Left out, the slider keeps its own, from `defaultValue`. */
  value?: number | undefined;
  defaultValue?: number | undefined;
  /** The range; default 0 to 100. */
  min?: number | undefined;
  max?: number | undefined;
  /** What the value snaps to, and what one arrow key moves it by; default 1. */
  step?: number | undefined;
  disabled?: boolean | undefined;
  /** The value it asks for, snapped to the step, as often as it changes during a drag. */
  onValueChange?: ((value: number, details: ChangeDetails) => void) | undefined;
  /** The change ended (the pointer lifted, a key's step done): the value it ended at, once. */
  onValueCommit?: ((value: number, details: ChangeDetails) => void) | undefined;
}

const finite = (v: number | undefined, or: number) => (v !== undefined && Number.isFinite(v) ? v : or);

/**
 * The slider's primitive (ui-sdk's `sliderPrimitive`): `Root` (role
 * slider, full width by default, with `focus-visible:@Focus.ring` and `px-2.5`
 * track inset so the thumb never clips at 0%/100%), `Track`, `Range` and
 * `Thumb` using RTL logical `start:` positioning.
 */
export const SliderPrimitive = definePrimitive({
  name: "Slider",
  options: { value: "number", defaultValue: "number", min: "number", max: "number", step: "number", onValueChange: "callback", onValueCommit: "callback" },
  state: (o: SliderOptions) => ({ value: finite(o.value ?? o.defaultValue, finite(o.min, 0)), disabled: o.disabled === true }),
  sync: (o) => ({ disabled: o.disabled === true, ...(o.value === undefined ? {} : { value: finite(o.value, finite(o.min, 0)) }) }),
  api: (ctx) => {
    const change = createChange(ctx);
    const min = () => finite(ctx.options().min, 0);
    const max = () => finite(ctx.options().max, 100);
    const step = () => {
      const s = ctx.options().step ?? 1;
      return Number.isFinite(s) && s > 0 ? s : 1;
    };
    return {
      min,
      max,
      step,
      ...createRange({
        value: () => ctx.store().value,
        min,
        max,
        step,
        disabled: () => ctx.store().disabled,
        setValue: (v, why) => change("value", v, why),
        onCommit: (v, why) => ctx.options().onValueCommit?.(v, createDetails((why.reason ?? "step") as ChangeReason, why as ChangeOptions)),
      }),
    };
  },
  slots: (slot) => ({
    root: slot({ class: "w-full px-2.5 group/slider flex-row items-center min-h-control rounded-control focus-visible:@Focus.ring", use: (api) => [api.track] }),
    track: slot({ attrs: (s) => ({ disabled: s.disabled }) }),
    range: slot({ class: "start-0", attrs: (_s, p) => ({ style: { width: `${p.api.share() * 100}%` } }) }),
    thumb: slot({
      class: "rtl:translate-x-1/2 group-focus-visible/slider:scale-110 group-focus-visible/slider:ring-regular group-focus-visible/slider:ring-focus",
      attrs: (s, p) => ({ disabled: s.disabled, style: { start: `${p.api.share() * 100}%` } }),
    }),
  }),
  agent: { actions: ["set", "increment", "decrement"], args: { set: "number" } },
});

export interface SliderProps extends SliderOptions {
  /** A stable id: the probe's `#id`, and with no `value` its own value is checkpointed. */
  id?: string | undefined;
  /** What a screen reader calls it ("Music volume"). */
  label?: string | undefined;
  /** The value as words for screen readers ("80%"). */
  valueText?: string | undefined;
  /** Optional tick marks along the track: `true` for step ticks (capped), a count of evenly spaced ticks, or explicit values. */
  ticks?: boolean | number | readonly number[] | undefined;
  /** Draw a bipolar center notch (`true` uses `0` when `min < 0 < max`, else midpoint; or pass an explicit origin value) and anchor the fill from it. */
  centerMark?: boolean | number | undefined;
  /** Show a value readout: `true` / `"drag"` floats above the thumb on drag or focus, `"always"` stays visible above the thumb, or `"inline"` places a tabular readout beside the track. */
  showValue?: boolean | "drag" | "always" | "inline" | undefined;
  /** Format the value shown inside the readout. */
  formatValue?: ((value: number) => string) | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
}

function tickFractions(ticks: SliderProps["ticks"], min: number, max: number, step: number): number[] {
  if (!ticks || max <= min) return [];
  if (Array.isArray(ticks)) {
    return ticks
      .filter((v) => Number.isFinite(v) && v >= min && v <= max)
      .map((v) => (v - min) / (max - min));
  }
  if (typeof ticks === "number") {
    const n = Math.min(21, Math.max(2, Math.floor(ticks)));
    return Array.from({ length: n }, (_, i) => i / (n - 1));
  }
  const steps = Math.round((max - min) / Math.max(step, 1e-6));
  if (steps <= 0 || steps > 20) return [0, 0.25, 0.5, 0.75, 1];
  return Array.from({ length: steps + 1 }, (_, i) => i / steps);
}

/**
 * A value picked along a track (`Slider`): full width by default, inset track
 * so the thumb never clips at 0%/100%, focus-visible ring & thumb highlight,
 * RTL logical `start:` positioning, hold-accelerated keyboard/d-pad stepping,
 * bipolar `centerMark`, optional tick marks and value readout bubble/inline.
 */
export function Slider(props: SliderProps): UiChild {
  const inst = SliderPrimitive.use(() => props);
  const marks = () => tickFractions(props.ticks, inst.api.min(), inst.api.max(), inst.api.step());
  const bubbleMode = () => props.showValue;
  const centerFraction = (): number | null => {
    const cm = props.centerMark;
    if (cm === undefined || cm === false) return null;
    const lo = inst.api.min();
    const hi = inst.api.max();
    if (hi <= lo) return null;
    const origin = typeof cm === "number" && Number.isFinite(cm) ? cm : lo < 0 && hi > 0 ? 0 : (lo + hi) / 2;
    return Math.min(1, Math.max(0, (origin - lo) / (hi - lo)));
  };
  const rangeStyle = () => {
    const cf = centerFraction();
    const sh = inst.api.share();
    if (cf === null) return { width: `${sh * 100}%` };
    const start = Math.min(cf, sh);
    const width = Math.abs(sh - cf);
    return { start: `${start * 100}%`, width: `${width * 100}%` };
  };
  const formatted = () => {
    const v = inst.state().value;
    return props.formatValue ? props.formatValue(v) : formatNumber(v);
  };
  const sliderRoot = (rootClass?: string) =>
    inst.part("root", {
      id: props.id,
      label: props.label,
      valueText: props.valueText,
      class: rootClass ?? props.class,
      children: inst.part("track", {
        children: [
          inst.part("range", { style: rangeStyle() }),
          <Show when={centerFraction() !== null}>
            <View
              class="absolute top-1/2 -translate-y-1/2 -translate-x-1/2 rtl:translate-x-1/2 w-line-thick h-meter-lg rounded-capsule bg-fg-muted/80 pointer-events-none"
              style={{ start: `${(centerFraction() ?? 0.5) * 100}%` }}
            />
          </Show>,
          <Show when={marks().length > 0}>
            <For each={marks()} key={(f) => f}>
              {(f) => (
                <View
                  class="absolute top-1/2 -translate-y-1/2 -translate-x-1/2 rtl:translate-x-1/2 size-dot-xs rounded-capsule bg-fg-subtle/50 data-passed:bg-accent-fg/75 pointer-events-none transition-colors duration-instant"
                  data-passed={f() <= inst.api.share() || undefined}
                  style={{ start: `${f() * 100}%` }}
                />
              )}
            </For>
          </Show>,
          inst.part("thumb", {
            children: (
              <Show when={Boolean(bubbleMode()) && bubbleMode() !== "inline"}>
                <View
                  class={`absolute bottom-full start-1/2 -translate-x-1/2 mb-2 pointer-events-none transition duration-instant ease-out starting:opacity-0 starting:scale-90 ${packClass("Slider", "bubble")} ${bubbleMode() === "always" ? "flex" : "hidden group-data-dragging/slider:flex group-focus-visible/slider:flex"}`}
                >
                  <Text class="tabular-nums whitespace-nowrap">{formatted()}</Text>
                </View>
              </Show>
            ),
          }),
        ],
      }),
    });

  return (
    <Show when={bubbleMode() === "inline"} fallback={sliderRoot()}>
      <View class={`flex-row items-center gap-sm w-full ${props.class ?? ""}`}>
        {sliderRoot("grow min-w-0")}
        <Text class="@Layout.content min-w-lg text-end text-sm font-semibold tabular-nums text-fg">{formatted()}</Text>
      </View>
    </Show>
  );
}

const change = () => {};

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<SliderProps>> = {
  default: { value: 70, label: "Music volume", onValueChange: change, class: "w-6xl" },
  ticks: { value: 50, min: 0, max: 100, step: 25, ticks: true, showValue: "always", label: "Difficulty scale", onValueChange: change, class: "w-6xl" },
  bipolar: { value: 18, min: -50, max: 50, step: 1, centerMark: true, showValue: "inline", label: "Camera bias", onValueChange: change, class: "w-6xl" },
  empty: { value: 0, label: "Shake", onValueChange: change, class: "w-6xl" },
  full: { value: 100, label: "Brightness", onValueChange: change, class: "w-6xl" },
  disabled: { value: 40, label: "Voice volume", disabled: true, onValueChange: change, class: "w-6xl" },
};
