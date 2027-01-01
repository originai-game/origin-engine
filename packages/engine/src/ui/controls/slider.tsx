import {
  For,
  Show,
  Text,
  View,
  apiEvent,
  createDetails,
  createRange,
  createSignal,
  formatNumber,
  untrack,
  useWorld,
  type ChangeDetails,
  type ChangeOptions,
  type ChangeReason,
  type UiChild,
  type UiEvent,
  usePart,
  Image,
} from "@origingame/engine/ui";

/** Shared value and interaction options for `Slider`. */
export interface SliderOptions {
  /** Current controlled value. */
  value?: number | undefined;
  /** Initial value when uncontrolled. */
  defaultValue?: number | undefined;
  /** Minimum slider value (default `0`). */
  min?: number | undefined;
  /** Maximum slider value (default `100`). */
  max?: number | undefined;
  /** Stepping increment along the range (default `1`). */
  step?: number | undefined;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  /** Axis orientation of the slider track (default `"horizontal"`). */
  orientation?: "horizontal" | "vertical" | undefined;
  /** Fired whenever the slider value changes. */
  onValueChange?: ((value: number, details: ChangeDetails) => void) | undefined;
  /** Fired once when a drag or key step commits. */
  onValueCommit?: ((value: number, details: ChangeDetails) => void) | undefined;
}

/** Props accepted by `Slider`. */
export interface SliderProps extends SliderOptions {
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Renders `label` visibly beside or above the slider when true. */
  showLabel?: boolean | undefined;
  /** Human-readable value text announced to screen readers. */
  valueText?: string | undefined;
  /** Number of discrete visual segments along the track. */
  segments?: number | undefined;
  /** Renders a midpoint tick mark on the slider track. */
  centerMark?: boolean | number | undefined;
  /** Shows a numeric readout beside or above the slider (`"inline"`, `"bubble"`, or `"none"`). */
  readout?: "inline" | "bubble" | "none" | undefined;
  /** Formats the numeric slider value for display and screen readers. */
  formatValue?: ((value: number) => string) | undefined;
  /** The skin's part it is drawn with (default `slider`): its class and frame are the channel; its pieces are `fill` and `thumb` (each a picture, if it has one), `notch`, `centre`, `grip` (the whole that takes the press), `bubble`, `label` and `value`. Pictures are drawn as they stand, so an upright slider takes a part of its own, drawn upright. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
}

const finite = (v: number | undefined, or: number) => (v !== undefined && Number.isFinite(v) ? v : or);

function segmentFractions(segments: number | undefined, min: number, max: number): number[] {
  if (max <= min || segments === undefined) return [];
  const n = Math.min(40, Math.max(0, Math.floor(segments)));
  return n < 2 ? [] : Array.from({ length: n - 1 }, (_, i) => (i + 1) / n);
}

/**
 * Accessible range slider supporting pointer drag, keyboard stepping, vertical orientation, and optional readout.
 *
 * Also known as: volume slider, range input, sensitivity slider
 */
export function Slider(props: SliderProps): UiChild {
  const look = usePart("slider", () => props.part);
  const world = useWorld();
  const min = () => finite(props.min, 0);
  const max = () => finite(props.max, 100);
  const step = () => {
    const s = props.step ?? 1;
    return Number.isFinite(s) && s > 0 ? s : 1;
  };
  const disabled = () => props.disabled === true;
  const vertical = () => props.orientation === "vertical";

  const internal = createSignal(untrack(() => finite(props.value ?? props.defaultValue, min())));
  const currentValue = () => (props.value !== undefined ? finite(props.value, min()) : internal());

  const commitChange = (next: number, why: ChangeOptions<string> = {}) => {
    if (disabled() || Object.is(currentValue(), next)) return false;
    const details = createDetails<ChangeReason>((why.reason ?? "imperative") as ChangeReason, {
      source: why.source,
      event: why.event ?? apiEvent(world, "value"),
    });
    props.onValueChange?.(next, details);
    if (details.canceled) return false;
    if (props.value === undefined) internal.set(next);
    return true;
  };

  const range = createRange({
    value: currentValue,
    min,
    max,
    step,
    disabled,
    vertical,
    setValue: commitChange,
    onCommit: (v, why) =>
      props.onValueCommit?.(
        v,
        createDetails<ChangeReason>((why.reason ?? "step") as ChangeReason, {
          source: why.source,
          event: why.event ?? apiEvent(world, "value"),
        }),
      ),
  });

  const onAgent = (e: UiEvent) => {
    if (disabled()) return;
    if (e.key === "set") {
      const n = Number(e.value);
      if (e.value.trim() !== "" && Number.isFinite(n)) {
        range.set(n, { reason: "imperative", source: "agent", event: e });
      }
    } else if (e.key === "increment") {
      range.increment({ reason: "step", source: "agent", event: e });
    } else if (e.key === "decrement") {
      range.decrement({ reason: "step", source: "agent", event: e });
    }
  };

  // The fill's picture stays the channel's length while the fill that uncovers it shortens.
  const channel = createSignal(0);
  const marks = () => segmentFractions(props.segments, min(), max());
  const readout = () => props.readout ?? "inline";
  const centerFraction = (): number | null => {
    const cm = props.centerMark;
    if (cm === undefined || cm === false) return null;
    const lo = min();
    const hi = max();
    if (hi <= lo) return null;
    const origin = typeof cm === "number" && Number.isFinite(cm) ? cm : lo < 0 && hi > 0 ? 0 : (lo + hi) / 2;
    return Math.min(1, Math.max(0, (origin - lo) / (hi - lo)));
  };

  const rangeStyle = () => {
    const cf = centerFraction();
    const sh = range.share();
    if (vertical()) {
      if (cf === null) return { bottom: "0%", height: `${sh * 100}%` };
      return { bottom: `${Math.min(cf, sh) * 100}%`, height: `${Math.abs(sh - cf) * 100}%` };
    }
    if (cf === null) return { start: "0%", width: `${sh * 100}%` };
    return { start: `${Math.min(cf, sh) * 100}%`, width: `${Math.abs(sh - cf) * 100}%` };
  };

  /** Where the fill begins along the channel. */
  const rangeStart = () => Math.min(centerFraction() ?? 0, range.share());

  const thumbStyle = () =>
    vertical() ? { bottom: `${range.share() * 100}%` } : { start: `${range.share() * 100}%` };

  const formatted = () => {
    if (props.valueText) return props.valueText;
    const v = currentValue();
    return props.formatValue ? props.formatValue(v) : formatNumber(v);
  };

  const sliderTrack = (growClass: string) => (
    <View
      {...range.trackProps()}
      data-disabled={disabled() || undefined}
      feedback={look().feedback}
      agentId={props.id}
      agentActions="set increment decrement"
      onAgent={onAgent}
      label={props.label}
      valueText={formatted()}
      class={`group/part flex items-center justify-center ${look().piece("grip")} ${
        vertical() ? "py-2.5 min-w-10 h-full" : "px-2.5 min-h-10"
      } ${growClass}`}
    >
      <View
        disabled={disabled() || undefined}
        frame={look().frame}
        onLayout={look().image("fill") ? (e) => channel.set((vertical() ? e.bounds?.height : e.bounds?.width) ?? 0) : undefined}
        class={`relative z-0 ${vertical() ? "h-full w-1" : "w-full h-1"} ${look().class}`}
      >
        <View
          class={`absolute ${vertical() ? "inset-x-0" : "inset-y-0"} ${look().piece("fill")}`}
          style={rangeStyle()}
        >
          <Show when={look().image("fill")}>
            <View class="absolute inset-0 overflow-hidden">
              <Image
                hidden
                src={look().image("fill")!}
                class={`absolute max-w-none max-h-none ${vertical() ? "inset-x-0 w-full" : "inset-y-0 h-full"}`}
                style={
                  vertical()
                    ? { bottom: `${-rangeStart() * channel()}px`, height: `${channel()}px` }
                    : { start: `${-rangeStart() * channel()}px`, width: `${channel()}px` }
                }
              />
            </View>
          </Show>
        </View>
        <For each={marks()} key={(f) => f}>
          {(f) => (
            <View
              hidden
              data-passed={f() <= range.share() || undefined}
              class={`absolute pointer-events-none ${look().piece("notch")} ${
                vertical() ? "inset-x-0 h-px" : "inset-y-0 w-px"
              }`}
              style={vertical() ? { bottom: `${f() * 100}%` } : { start: `${f() * 100}%` }}
            />
          )}
        </For>
        <Show when={centerFraction() !== null}>
          <View
            class={`absolute pointer-events-none ${look().piece("centre")} ${
              vertical()
                ? "inset-x-0 h-0.5 translate-y-1/2"
                : "inset-y-0 w-0.5 -translate-x-1/2 rtl:translate-x-1/2"
            }`}
            style={
              vertical()
                ? { bottom: `${(centerFraction() ?? 0.5) * 100}%` }
                : { start: `${(centerFraction() ?? 0.5) * 100}%` }
            }
          />
        </Show>
        <View
          disabled={disabled() || undefined}
          class={`absolute z-1 ${
            vertical()
              ? "w-4 h-1 left-1/2 -translate-x-1/2 translate-y-1/2"
              : "w-1 h-4 top-1/2 -translate-y-1/2 -translate-x-1/2 rtl:translate-x-1/2"
          } ${look().piece("thumb")}`}
          style={thumbStyle()}
        >
          <Show when={look().image("thumb")}>
            <Image hidden src={look().image("thumb")!} class="absolute inset-0 size-full object-contain" />
          </Show>
          <Show when={readout() === "bubble"}>
            <View class={`absolute bottom-full start-1/2 -translate-x-1/2 rtl:translate-x-1/2 mb-2 pointer-events-none hidden group-data-dragging/part:flex group-focus-visible/part:flex ${look().piece("bubble")}`}>
              <Text class="whitespace-nowrap">{formatted()}</Text>
            </View>
          </Show>
        </View>
      </View>
    </View>
  );

  return (
    <View
      class={`${vertical() ? "flex-col items-center gap-2 h-full" : "flex-col gap-1"} ${props.class ?? (vertical() ? "h-40" : "w-full")}`}
    >
      <Show when={props.showLabel && props.label}>
        <Text class={look().piece("label")}>{props.label}</Text>
      </Show>
      <View class={`${vertical() ? "flex-col items-center gap-2 grow min-h-0" : "flex-row items-center gap-3 w-full"}`}>
        {sliderTrack(vertical() ? "grow min-h-0" : "grow min-w-0")}
        <Show when={readout() === "inline"}>
          <Text
            hidden
            class={`min-w-12 text-end ${look().piece("value")}`}
          >
            {formatted()}
          </Text>
        </Show>
      </View>
    </View>
  );
}
