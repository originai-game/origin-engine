import { For, Show, View, createEffect, createSignal, packClass, untrack, useClock } from "@origingame/engine/ui";

export type ProgressSize = "sm" | "md" | "lg";

const TRACK_SIZE: Record<ProgressSize, string> = {
  sm: "h-meter-thin",
  md: "h-meter",
  lg: "h-meter-lg",
};

export interface ProgressProps {
  /** How far the work is, as a percentage from 0 to 100 (clamped): NSH base's and gpui-base's range. */
  value: number;
  /** The extent is unknown (connecting, preparing): `value` is ignored, screen readers hear no value, and an animated sliding bar sweeps across the track. Default false. */
  indeterminate?: boolean | undefined;
  /** Track height step: `"sm"`, `"md"` (default), or `"lg"`. */
  size?: ProgressSize | undefined;
  /** Show a delayed damage-drain ghost trail behind the fill (lags only on decrease: holds 0.3 s of world time, then drains; snaps cleanly on increase/heal). Default false. */
  trail?: boolean | undefined;
  /** Explicit trail percentage (0..100, clamped) for damage preview or static display when `trail` is enabled: it replaces the drain, and shows only while above `value`. */
  trailValue?: number | undefined;
  /** Optional segment count (e.g. `4` or `5` divides the track with crisp tick notches), at most 20; below 2: no notches. */
  segments?: number | undefined;
  /** Low-value critical threshold (0..100): pulses urgently with `data-critical` when `0 < value <= critical`. Absent: never. */
  critical?: number | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
  /** What screen readers say is in progress; none when absent. */
  label?: string | undefined;
}

const clampPct = (v: number) => (Number.isFinite(v) ? Math.min(Math.max(v, 0), 100) : 0);

/**
 * Shows the player how far something has got (a download, a chapter, a boss's health) as a filled bar from `value` out of 100, or a sweep while unknown.
 * A linear progress bar (`Progress`): supports `sm`/`md`/`lg` thickness,
 * delayed decrease-only damage `trail`, `segments` tick notches, low-value
 * `critical` pulse state, and a smooth sliding shimmer sweep while `indeterminate`.
 *
 * Also known as: progress bar, loading bar, meter, completion bar, xp bar, gauge, percentage bar.
 */
export function Progress(props: ProgressProps) {
  const size = () => props.size ?? "md";
  const percent = () => clampPct(props.value);
  const clock = useClock();
  const initial = untrack(percent);
  const trailPct = createSignal(initial);
  const draining = createSignal(false);
  let prevTarget = initial;
  let holdUntil = 0;

  createEffect(() => {
    const target = percent();
    const c = untrack(clock);
    const now = c.tick * c.dt;
    if (!props.trail || props.indeterminate) {
      prevTarget = target;
      trailPct.set(target);
      draining.set(false);
      return;
    }
    if (target >= prevTarget) {
      // Heal / gain: snap trail immediately so healing never lags.
      prevTarget = target;
      trailPct.set(target);
      draining.set(false);
    } else {
      // Damage / decrease: hold briefly then drain smoothly on the world clock.
      const held = Math.max(untrack(trailPct), prevTarget);
      prevTarget = target;
      holdUntil = now + 0.3;
      trailPct.set(held);
      draining.set(held > target);
    }
  });

  createEffect(() => {
    if (!props.trail || props.indeterminate || props.trailValue !== undefined || !draining()) return;
    const c = clock();
    const target = untrack(percent);
    const current = untrack(trailPct);
    if (current <= target) {
      draining.set(false);
      return;
    }
    const now = c.tick * c.dt;
    if (now < holdUntil) return;
    const dt = Math.max(0, c.dt);
    const diff = current - target;
    const step = Math.max(diff * Math.min(1, dt * 6), 18 * dt);
    const next = Math.max(target, current - step);
    trailPct.set(next);
    if (next <= target) draining.set(false);
  });

  const effectiveTrail = () => {
    if (!props.trail || props.indeterminate) return 0;
    const base = props.trailValue !== undefined ? clampPct(props.trailValue) : trailPct();
    return base > percent() ? base : 0;
  };
  const notchFractions = () => {
    const count = props.segments ? Math.min(20, Math.floor(props.segments)) : 0;
    if (count < 2) return [];
    return Array.from({ length: count - 1 }, (_, i) => ((i + 1) / count) * 100);
  };
  const isCritical = () =>
    !props.indeterminate &&
    props.critical !== undefined &&
    Number.isFinite(props.critical) &&
    percent() > 0 &&
    percent() <= props.critical;

  return (
    <View
      role="progressbar"
      label={props.label}
      valueMin={props.indeterminate ? undefined : 0}
      valueMax={props.indeterminate ? undefined : 100}
      valueNow={props.indeterminate ? undefined : percent()}
      busy={props.indeterminate}
      data-critical={isCritical() || undefined}
      class={`relative overflow-hidden ${packClass("Progress", "track", size())} ${TRACK_SIZE[size()]} ${props.class ?? ""}`}
    >
      <Show when={effectiveTrail() > 0}>
        <View
          class="absolute inset-y-0 start-0 rounded-capsule bg-danger-hi/65 pointer-events-none"
          style={{ width: `${effectiveTrail()}%` }}
        />
      </Show>
      <View
        class={`relative h-full min-w-dot-lg ${packClass("Progress", "fill")} ${packClass("Bar", "fill")} data-empty:hidden ${isCritical() ? "bg-none bg-danger-hi animate-pulse" : ""} ${props.indeterminate ? `w-1/3 bg-linear-to-r from-accent/60 via-accent to-accent/60 animate-shimmer ${packClass("Progress", "indeterminate")}` : ""}`}
        data-empty={!props.indeterminate && percent() <= 0}
        style={props.indeterminate ? undefined : { width: `${percent()}%` }}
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

export const fixtures: Record<string, Partial<ProgressProps>> = {
  trail: { value: 44, trail: true, trailValue: 76, segments: 4, size: "lg", label: "Boss health", class: "w-pane-xs" },
  large: { value: 68, size: "lg", label: "Download", class: "w-pane-xs" },
  critical: { value: 18, critical: 25, segments: 5, size: "lg", label: "Shield integrity", class: "w-pane-xs" },
  third: { value: 33, label: "Chapter progress", class: "w-pane-xs" },
  empty: { value: 0, label: "Experience", class: "w-pane-xs" },
  full: { value: 100, label: "Experience", class: "w-pane-xs" },
  indeterminate: { value: 0, indeterminate: true, label: "Connecting", class: "w-pane-xs" },
};
