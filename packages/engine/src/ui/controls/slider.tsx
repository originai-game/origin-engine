import { For, Show, Text, View, createChange, createDetails, createRange, definePrimitive, formatNumber, type ChangeDetails, type ChangeOptions, type ChangeReason, type UiChild } from "@origingame/engine/ui";

export interface SliderOptions {
  /** Current controlled value. */
  value?: number | undefined;
  defaultValue?: number | undefined;
  min?: number | undefined;
  max?: number | undefined;
  step?: number | undefined;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  onValueChange?: ((value: number, details: ChangeDetails) => void) | undefined;
  onValueCommit?: ((value: number, details: ChangeDetails) => void) | undefined;
}

const finite = (v: number | undefined, or: number) => (v !== undefined && Number.isFinite(v) ? v : or);

const SliderPrimitive = definePrimitive({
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
    root: slot({ class: "px-2.5 group/slider flex-row items-center min-h-10 rounded-md focus-visible:outline-2 focus-visible:outline-amber-400/80 disabled:opacity-40", use: (api) => [api.track] }),
    track: slot({ class: "relative w-full h-2 rounded-full bg-black/55 border border-white/10", attrs: (s) => ({ disabled: s.disabled }) }),
    range: slot({ class: "absolute inset-y-0 start-0 rounded-full bg-amber-400", attrs: (_s, p) => ({ style: { width: `${p.api.share() * 100}%` } }) }),
    segment: slot<{ value: string; at: number; passed: boolean }>({
      class: "absolute inset-y-0 w-px bg-black/50 pointer-events-none",
      state: (_s, p) => ({ passed: p.props.passed }),
      attrs: (_s, p) => ({ hidden: true, style: { start: `${p.props.at * 100}%` } }),
    }),
    thumb: slot({
      class: "absolute top-1/2 -translate-y-1/2 -translate-x-1/2 rtl:translate-x-1/2 size-4 rounded-full bg-zinc-100 border border-white/60 shadow-plate group-hover/slider:scale-110 group-focus-visible/slider:scale-110 transition duration-100",
      attrs: (s, p) => ({ disabled: s.disabled, style: { start: `${p.api.share() * 100}%` } }),
    }),
  }),
  agent: { actions: ["set", "increment", "decrement"], args: { set: "number" } },
});

export interface SliderProps extends SliderOptions {
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Human-readable value text announced to screen readers. */
  valueText?: string | undefined;
  /** Number of discrete visual segments along the track. */
  segments?: number | undefined;
  /** Renders a midpoint tick mark on the slider track. */
  centerMark?: boolean | number | undefined;
  /** Shows a numeric readout beside the slider. */
  readout?: "inline" | "bubble" | "none" | undefined;
  /** Formats the numeric slider value for display and screen readers. */
  formatValue?: ((value: number) => string) | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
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

/** Accessible range slider supporting pointer drag, keyboard stepping, and optional readout. */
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
              class="absolute inset-y-0 w-0.5 -translate-x-1/2 rtl:translate-x-1/2 pointer-events-none bg-white/50"
              style={{ start: `${(centerFraction() ?? 0.5) * 100}%` }}
            />
          </Show>,
          inst.part("thumb", {
            children: (
              <Show when={readout() === "bubble"}>
                <View class="absolute bottom-full start-1/2 -translate-x-1/2 mb-2 px-2 py-0.5 rounded bg-zinc-950/92 border border-white/15 text-xs font-mono text-zinc-100 shadow-plate pointer-events-none hidden group-data-dragging/slider:flex group-focus-visible/slider:flex">
                  <Text class="whitespace-nowrap">{formatted()}</Text>
                </View>
              </Show>
            ),
          }),
        ],
      }),
    });

  return (
    <Show when={readout() === "inline"} fallback={<View class={`flex-row items-center ${props.class ?? "w-full"}`}>{sliderRoot("grow min-w-0")}</View>}>
      <View class={`flex-row items-center gap-3 ${props.class ?? "w-full"}`}>
        {sliderRoot("grow min-w-0")}
        <Text class="min-w-12 text-end text-sm font-mono tabular-nums text-zinc-200" hidden>{formatted()}</Text>
      </View>
    </Show>
  );
}
