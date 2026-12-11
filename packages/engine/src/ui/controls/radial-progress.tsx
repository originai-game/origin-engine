import { Show, Text, View, type UiChild } from "@origingame/engine/ui";

/** Preset diameter size for `RadialProgress`. */
export type RadialProgressSize = "sm" | "md" | "lg";

const SIZE_CLASS: Record<RadialProgressSize, string> = {
  sm: "size-8",
  md: "size-12",
  lg: "size-16",
};

/** Props accepted by `RadialProgress`. */
export interface RadialProgressProps {
  /** Current progress value between `0` and `max`. */
  value: number;
  /** Maximum value corresponding to a full 360-degree ring (default `100`). */
  max?: number | undefined;
  /** Preset diameter token (`"sm"`, `"md"`, `"lg"`). Overridable via `class`. */
  size?: RadialProgressSize | undefined;
  /** Ring stroke thickness in CSS pixels (default `4`). */
  thickness?: number | undefined;
  /** Starting clock angle in degrees where `0` is 12 o'clock and positive goes clockwise (default `0`). */
  startAngle?: number | undefined;
  /** Sweeps counter-clockwise when true (default `false`). */
  ccw?: boolean | undefined;
  /** Renders analytic rounded arc caps on the GPU (`sd_arc_round`, default `true`). */
  roundCap?: boolean | undefined;
  /** Renders the background track ring behind the active arc (default `true`). */
  showTrack?: boolean | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Human-readable value text announced to screen readers and probes. */
  valueText?: string | undefined;
  /** Additional Tailwind utility classes applied to the outer ring container. */
  class?: string | undefined;
  /** Additional Tailwind classes applied to the background track ring. */
  trackClass?: string | undefined;
  /** Additional Tailwind classes applied to the GPU-wiped active progress arc. */
  fillClass?: string | undefined;
  /** Additional Tailwind classes applied to auto-wrapped center label text. */
  labelClass?: string | undefined;
  /** Optional center content (countdown number, icon, percentage). */
  children?: any;
}

/**
 * GPU-rendered circular ring gauge powered by native `wipe` and analytic `wipeRound` (`sd_arc_round`) caps.
 *
 * Also known as: cooldown ring, hold ring, countdown ring, circular progress, timer ring, gauge
 */
export function RadialProgress(props: RadialProgressProps): UiChild {
  const max = () => {
    const m = props.max ?? 100;
    return Number.isFinite(m) && m > 0 ? m : 100;
  };
  const clampedValue = () => {
    const v = props.value;
    return Number.isFinite(v) ? Math.min(max(), Math.max(0, v)) : 0;
  };
  const fraction = () => clampedValue() / max();
  const thickness = () => {
    const t = props.thickness ?? 4;
    return Number.isFinite(t) && t > 0 ? t : 4;
  };

  const renderCenter = () => {
    const ch = props.children;
    if (ch === undefined || ch === null || ch === false) return null;
    return typeof ch === "string" || typeof ch === "number" ? (
      <Text class={`text-xs font-mono font-semibold tabular-nums text-fg text-trim ${props.labelClass ?? ""}`}>
        {String(ch)}
      </Text>
    ) : (
      ch
    );
  };

  return (
    <View
      role="progressbar"
      label={props.label}
      valueText={props.valueText}
      valueMin={0}
      valueMax={max()}
      valueNow={clampedValue()}
      class={`relative flex items-center justify-center shrink-0 ${SIZE_CLASS[props.size ?? "md"]} ${props.class ?? ""}`}
    >
      <Show when={props.showTrack !== false}>
        <View
          class={`absolute inset-0 rounded-full border-tint/15 pointer-events-none ${props.trackClass ?? ""}`}
          style={{ borderWidth: `${thickness()}px` }}
        />
      </Show>
      <Show when={fraction() > 0}>
        <View
          wipe={fraction()}
          wipeStart={((props.startAngle ?? 0) * Math.PI) / 180}
          wipeCcw={props.ccw === true}
          wipeRound={props.roundCap !== false}
          class={`absolute inset-0 rounded-full border-accent pointer-events-none ${props.fillClass ?? ""}`}
          style={{ borderWidth: `${thickness()}px` }}
        />
      </Show>
      <View class="relative flex items-center justify-center pointer-events-none">
        {renderCenter()}
      </View>
    </View>
  );
}
