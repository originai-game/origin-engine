import { For, Show, View, createEffect, createSignal, packClass, untrack, useClock } from "@origingame/engine/ui";

export type MeterRegion = "optimum" | "suboptimum" | "poor";
export type MeterSize = "sm" | "md" | "lg";

const TRACK_SIZE: Record<MeterSize, string> = {
  sm: "h-meter-thin",
  md: "h-meter",
  lg: "h-meter-lg",
};

export interface MeterProps {
  value: number;
  /** The range; default 0 to 1. */
  min?: number | undefined;
  max?: number | undefined;
  /** Where the value lies against the meter's optimum: dressed via `Meter.fill.<region>`. */
  region?: MeterRegion | undefined;
  /** Track height step: `"sm"`, `"md"` (default), or `"lg"`. */
  size?: MeterSize | undefined;
  /** Show a delayed damage-drain ghost trail behind the fill (lags only on decrease; snaps cleanly on increase/heal). */
  trail?: boolean | undefined;
  /** Explicit trail value in `[min, max]` for static display or damage preview when `trail` is enabled. */
  trailValue?: number | undefined;
  /** Optional segment notch count (e.g. `4` or `5` divides the track with crisp tick notches). */
  segments?: number | undefined;
  /** Low-value critical threshold in `[min, max]`: pulses urgently with `data-critical` when `min < value <= critical`. */
  critical?: number | undefined;
  class?: string | undefined;
  label?: string | undefined;
}

/**
 * A track whose fill wears its region's pack slot (`Meter.track` and
 * `Meter.fill.{optimum,suboptimum,poor}`), with optional decrease-only
 * damage `trail`, `segments` notches, and `critical` low-value pulse.
 */
export function Meter(props: MeterProps) {
  const size = () => props.size ?? "md";
  const region = () => props.region ?? "optimum";
  const min = () => (Number.isFinite(props.min) ? props.min! : 0);
  const max = () => (Number.isFinite(props.max) ? props.max! : 1);
  const value = () => (Number.isFinite(props.value) ? props.value : min());
  const toFraction = (v: number) => (max() > min() ? Math.min(Math.max((v - min()) / (max() - min()), 0), 1) : 0);
  const fraction = () => toFraction(value());

  const clock = useClock();
  const initial = untrack(fraction);
  const trailFrac = createSignal(initial);
  const draining = createSignal(false);
  let prevTarget = initial;
  let holdUntil = 0;

  createEffect(() => {
    const target = fraction();
    const c = untrack(clock);
    const now = c.tick * c.dt;
    if (!props.trail) {
      prevTarget = target;
      trailFrac.set(target);
      draining.set(false);
      return;
    }
    if (target >= prevTarget) {
      prevTarget = target;
      trailFrac.set(target);
      draining.set(false);
    } else {
      const held = Math.max(untrack(trailFrac), prevTarget);
      prevTarget = target;
      holdUntil = now + 0.3;
      trailFrac.set(held);
      draining.set(held > target);
    }
  });

  createEffect(() => {
    if (!props.trail || props.trailValue !== undefined || !draining()) return;
    const c = clock();
    const target = untrack(fraction);
    const current = untrack(trailFrac);
    if (current <= target) {
      draining.set(false);
      return;
    }
    const now = c.tick * c.dt;
    if (now < holdUntil) return;
    const dt = Math.max(0, c.dt);
    const diff = current - target;
    const step = Math.max(diff * Math.min(1, dt * 6), 0.18 * dt);
    const next = Math.max(target, current - step);
    trailFrac.set(next);
    if (next <= target) draining.set(false);
  });

  const effectiveTrail = () => {
    if (!props.trail) return 0;
    const base = props.trailValue !== undefined && Number.isFinite(props.trailValue) ? toFraction(props.trailValue) : trailFrac();
    return base > fraction() ? base : 0;
  };
  const notchFractions = () => {
    const count = props.segments ? Math.min(20, Math.floor(props.segments)) : 0;
    if (count < 2) return [];
    return Array.from({ length: count - 1 }, (_, i) => ((i + 1) / count) * 100);
  };
  const isCritical = () =>
    props.critical !== undefined &&
    Number.isFinite(props.critical) &&
    value() > min() &&
    value() <= props.critical;

  return (
    <View
      role="meter"
      label={props.label}
      valueMin={min()}
      valueMax={max()}
      valueNow={value()}
      data-region={region()}
      data-critical={isCritical() || undefined}
      class={`relative overflow-hidden ${packClass("Meter", "track")} ${TRACK_SIZE[size()]} ${props.class ?? ""}`}
    >
      <Show when={effectiveTrail() > 0}>
        <View
          class="absolute inset-y-0 start-0 rounded-capsule bg-danger-hi/65 pointer-events-none"
          style={{ width: `${effectiveTrail() * 100}%` }}
        />
      </Show>
      <View
        class={`relative h-full min-w-dot-lg ${packClass("Meter", "fill", region())} ${packClass("Bar", "fill")} data-empty:hidden ${isCritical() ? "animate-pulse" : ""}`}
        data-empty={fraction() <= 0}
        style={{ width: `${fraction() * 100}%` }}
      />
      <Show when={notchFractions().length > 0}>
        <For each={notchFractions()} key={(x) => x}>
          {(x) => (
            <View
              class="absolute inset-y-0 w-line bg-bg/55 pointer-events-none"
              style={{ start: `${x()}%` }}
            />
          )}
        </For>
      </Show>
    </View>
  );
}

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<MeterProps>> = {
  optimum: { value: 0.8 },
  suboptimum: { value: 0.5, region: "suboptimum", segments: 4 },
  poor: { value: 0.2, region: "poor", critical: 0.25, trail: true, trailValue: 0.52, size: "lg" },
};
