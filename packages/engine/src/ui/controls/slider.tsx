import { For, Show, Text, View, createChange, createDetails, createRange, definePrimitive, formatNumber, packClass, type ChangeDetails, type ChangeOptions, type ChangeReason, type UiChild } from "@origingame/engine/ui";

export interface SliderOptions {
  /** The value, from `min` to `max`. Given, the game owns it: a press, a drag or a key reports the next one with `onValueChange`. Left out, the slider keeps its own, from `defaultValue`. */
  value?: number | undefined;
  /** Its first value when the slider keeps its own (no `value`). Default `min`. */
  defaultValue?: number | undefined;
  /** The low end of the range; default 0. */
  min?: number | undefined;
  /** The high end of the range; default 100. */
  max?: number | undefined;
  /** What the value snaps to, and what one arrow key moves it by; default 1, as is anything not above 0. */
  step?: number | undefined;
  /** It cannot be changed, and its track and thumb take `disabled:` styles. Default false. */
  disabled?: boolean | undefined;
  /** The value it asks for, snapped to the step, as often as it changes during a drag. */
  onValueChange?: ((value: number, details: ChangeDetails) => void) | undefined;
  /** The change ended (the pointer lifted, a key's step done): the value it ended at, once. */
  onValueCommit?: ((value: number, details: ChangeDetails) => void) | undefined;
}

const finite = (v: number | undefined, or: number) => (v !== undefined && Number.isFinite(v) ? v : or);

/**
 * The slider's primitive (ui-sdk's `sliderPrimitive`): `Root` (role
 * slider, full width by default, with `focus-visible:@Focus.ring` and an
 * inset so the thumb never clips at 0% or 100%), `Track`, `Range`,
 * `Segment` (a notch, `data-passed` once the fill reaches it) and
 * `Thumb`, positioned with logical `start:` for right-to-left.
 */
export const SliderPrimitive = definePrimitive({
  name: "Slider",
  options: { value: "number", defaultValue: "number", min: "number", max: "number", step: "number", disabled: "boolean", onValueChange: "callback", onValueCommit: "callback" },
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
    root: slot({ class: "px-3 group/slider flex-row items-center min-h-control-lg rounded-control focus-visible:@Focus.ring", use: (api) => [api.track] }),
    track: slot({ attrs: (s) => ({ disabled: s.disabled }) }),
    range: slot({ class: "start-0", attrs: (_s, p) => ({ style: { width: `${p.api.share() * 100}%` } }) }),
    segment: slot<{ value: string; at: number; passed: boolean }>({
      state: (_s, p) => ({ passed: p.props.passed }),
      attrs: (_s, p) => ({ hidden: true, style: { start: `${p.props.at * 100}%` } }),
    }),
    thumb: slot({
      class: "rtl:translate-x-1/2 group-focus-visible/slider:scale-110",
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
  /** The value as words for screen readers ("80%"); the readout shows it too, over `formatValue`. Empty or absent: the number. */
  valueText?: string | undefined;
  /** How many segments notches cut the track into, at most 40: by default one per step when there are 2 to 20 steps, else ten; `0` or `1` for a plain track. */
  segments?: number | undefined;
  /** Draw a centre notch (`true` uses `0` when `min < 0 < max`, else the midpoint; or an explicit origin) and fill from it: a bias, a balance. */
  centerMark?: boolean | number | undefined;
  /** Where the value shows: `inline` (the default) a big figure after the track, `bubble` over the thumb while it is dragged or focused, `none` when the document shows it. */
  readout?: "inline" | "bubble" | "none" | undefined;
  /** How the readout writes the value, when `valueText` does not say it; default grouped digits (1,234). */
  formatValue?: ((value: number) => string) | undefined;
  /** Classes of the document that uses it, after its own; given, they replace its default `w-full`. */
  class?: string | undefined;
}

function segmentFractions(segments: number | undefined, min: number, max: number, step: number): number[] {
  if (max <= min) return [];
  let n = segments;
  if (n === undefined) {
    const steps = Math.round((max - min) / Math.max(step, 1e-6));
    n = steps >= 2 && steps <= 20 ? steps : 10;
  }
  n = Math.min(40, Math.max(0, Math.floor(n)));
  return n < 2 ? [] : Array.from({ length: n - 1 }, (_, i) => (i + 1) / n!);
}

/**
 * Lets the player set a number within a range (a volume, a field of view, a balance) by dragging along a track or stepping it, holding the chosen value.
 * A value picked along a track, as a game's options screen draws it: a
 * framed recessed track cut into segments, its gold fill lit from its
 * start (or from its `centerMark`) to an upright steel plate thumb with a
 * grip that turns gold while focused, and the value as a big figure beside
 * it (`readout`). Hold-accelerated keys and d-pad step
 * it; it fills its width, inset so the thumb never clips.
 *
 * Also known as: range slider, volume slider, scrubber, track bar, fader, setting slider.
 */
export function Slider(props: SliderProps): UiChild {
  const inst = SliderPrimitive.use(() => props);
  const marks = () => segmentFractions(props.segments, inst.api.min(), inst.api.max(), inst.api.step());
  const readout = () => props.readout ?? "inline";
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
    if (cf === null) return { start: "0%", width: `${sh * 100}%` };
    return { start: `${Math.min(cf, sh) * 100}%`, width: `${Math.abs(sh - cf) * 100}%` };
  };
  const formatted = () => {
    if (props.valueText) return props.valueText;
    const v = inst.state().value;
    return props.formatValue ? props.formatValue(v) : formatNumber(v);
  };
  const sliderRoot = (rootClass?: string) =>
    inst.part("root", {
      id: props.id,
      label: props.label,
      valueText: props.valueText,
      class: rootClass,
      children: inst.part("track", {
        children: [
          inst.part("range", { style: rangeStyle() }),
          <For each={marks()} key={(f) => f}>
            {(f) => inst.part("segment", { value: String(f()), at: f(), passed: f() <= inst.api.share() })}
          </For>,
          <Show when={centerFraction() !== null}>
            <View
              class={`absolute inset-y-0 w-line-thick -translate-x-1/2 rtl:translate-x-1/2 pointer-events-none ${packClass("Slider", "center")}`}
              style={{ start: `${(centerFraction() ?? 0.5) * 100}%` }}
            />
          </Show>,
          inst.part("thumb", {
            children: [
              <View class={packClass("Slider", "grip")} />,
              <Show when={readout() === "bubble"}>
                <View
                  class={`absolute bottom-full start-1/2 -translate-x-1/2 mb-2 pointer-events-none transition duration-instant ease-out starting:opacity-0 starting:scale-90 hidden group-data-dragging/slider:flex group-focus-visible/slider:flex ${packClass("Slider", "bubble")}`}
                >
                  <Text class="whitespace-nowrap">{formatted()}</Text>
                </View>
              </Show>,
            ],
          }),
        ],
      }),
    });

  return (
    <Show when={readout() === "inline"} fallback={<View class={`flex-row items-center ${props.class ?? "w-full"}`}>{sliderRoot("grow min-w-0")}</View>}>
      <View class={`flex-row items-center gap-md ${props.class ?? "w-full"}`}>
        {sliderRoot("grow min-w-0")}
        <Text class={packClass("Slider", "value")} hidden>{formatted()}</Text>
      </View>
    </Show>
  );
}

const change = () => {};

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<SliderProps>> = {
  volume: { value: 70, label: "Music volume", valueText: "70%", onValueChange: change, class: "w-pane-xs" },
  stepped: { value: 3, min: 1, max: 5, step: 1, label: "Enemy aggression", formatValue: (v) => ["", "Passive", "Calm", "Alert", "Fierce", "Brutal"][v] ?? "", onValueChange: change, class: "w-pane-xs" },
  bubble: { value: 90, min: 60, max: 120, step: 1, readout: "bubble", label: "Field of view", formatValue: (v) => `${v}°`, onValueChange: change, class: "w-pane-xs" },
  bipolar: { value: 18, min: -50, max: 50, step: 1, centerMark: true, label: "Audio balance", onValueChange: change, class: "w-pane-xs" },
  empty: { value: 0, label: "Screen shake", valueText: "Off", onValueChange: change, class: "w-pane-xs" },
  full: { value: 100, label: "Brightness", valueText: "100%", onValueChange: change, class: "w-pane-xs" },
  disabled: { value: 40, label: "Voice chat volume", valueText: "40%", disabled: true, onValueChange: change, class: "w-pane-xs" },
};
