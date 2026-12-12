import { For, Show, Text, View, createEffect, createSignal, untrack, useClock } from "@origingame/engine/ui";

export type ProgressSize = "sm" | "md" | "lg";
/** What a bar's fill says: `accent` (the theme's accent), or a status colour of the theme. */
export type ProgressTone = "accent" | "danger" | "warn" | "success" | "info";

const FILL: Record<ProgressTone, string> = {
  accent: "bg-accent",
  danger: "bg-danger-strong",
  warn: "bg-warn",
  success: "bg-success",
  info: "bg-info",
};

const TRACK_SIZE: Record<ProgressSize, string> = {
  sm: "h-1.5",
  md: "h-2.5",
  lg: "h-3.5",
};

export interface ProgressProps {
  /** How full the bar is, from 0 to `max`: a hero's health, a loader's percent. Clamped to that range. */
  value: number;
  /** What `value` is full at (a hero's maximum health); 100 without it, so `value` is a percentage. */
  max?: number | undefined;
  /** The fill's colour, from the theme: `accent` (the default), `danger` (health), `warn`, `success` (stamina) or `info` (mana, shield). `fillClass` draws any other fill. */
  tone?: ProgressTone | undefined;
  /** Shows an indeterminate animated bar instead of a fixed fraction. */
  indeterminate?: boolean | undefined;
  /** Control size token (`sm`, `md`, `lg`). */
  size?: ProgressSize | undefined;
  /** Shows what was just lost: when `value` drops, a paler bar holds the old value for 0.3 s, then drains to the new one. */
  trail?: boolean | undefined;
  /** Where the trail stands, in `value`'s units, for a game that paces the drain itself. */
  trailValue?: number | undefined;
  /** Divides the track into this many equal cells by notches (2 to 20): pips of health, charges. */
  segments?: number | undefined;
  /** The percentage of `max` at or under which the fill turns `danger` and pulses (25: the last quarter); never, without it. */
  critical?: number | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Additional Tailwind classes for the progress track container. */
  trackClass?: string | undefined;
  /** Additional Tailwind classes for the progress bar fill element. */
  fillClass?: string | undefined;
  /** Additional Tailwind classes for the delayed damage/drain trail element. */
  trailClass?: string | undefined;
  /** Additional Tailwind classes for the visible label text when `showLabel` is set. */
  labelClass?: string | undefined;
  /** Additional Tailwind classes for the optional `valueText` readout. */
  valueClass?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Renders `label` visibly above the progress bar when true. */
  showLabel?: boolean | undefined;
  /** Optional formatted value text rendered beside the label and exposed to probes. */
  valueText?: string | undefined;
}

const clampPct = (v: number) => (Number.isFinite(v) ? Math.min(Math.max(v, 0), 100) : 0);
/** `value` of `max` as a percentage; a `max` that is not a positive number counts as 100. */
const percentOf = (value: number, max: number | undefined) => clampPct(max !== undefined && Number.isFinite(max) && max > 0 ? (value / max) * 100 : value);

/**
 * Horizontal progress bar supporting determinate, segmented, critical, and trail states.
 *
 * Also known as: health bar, hp bar, boss bar, boss health bar, stamina bar, mana bar, shield bar, xp bar, posture bar, loading bar, cast bar, meter, trust meter, rev counter, tachometer, hearts, pips
 */
export function Progress(props: ProgressProps) {
  const size = () => props.size ?? "md";
  const percent = () => percentOf(props.value, props.max);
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
    // A record may refresh every tick even when this field didn't change.
    // Only actual recovery cancels an in-flight damage trail.
    if (target === prevTarget) return;
    if (target > prevTarget) {
      prevTarget = target;
      trailPct.set(target);
      draining.set(false);
    } else {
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
    const base = props.trailValue !== undefined ? percentOf(props.trailValue, props.max) : trailPct();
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

  const hasHeader = () => Boolean((props.showLabel && props.label) || props.valueText);

  const track = (extraClass?: string) => (
    <View
      role="progressbar"
      label={props.label}
      valueText={props.valueText}
      valueMin={props.indeterminate ? undefined : 0}
      valueMax={props.indeterminate ? undefined : 100}
      valueNow={props.indeterminate ? undefined : percent()}
      busy={props.indeterminate}
      data-critical={isCritical() || undefined}
      class={`relative overflow-hidden rounded-full bg-shade/60 border border-tint/10 shadow-sunk ${TRACK_SIZE[size()]} ${props.trackClass ?? ""} ${extraClass ?? ""}`}
    >
      <Show when={effectiveTrail() > 0}>
        <View
          class={`absolute inset-y-0 start-0 pointer-events-none transition-layout duration-150 ${props.trailClass ?? "bg-tint/35"}`}
          style={{ width: `${effectiveTrail()}%` }}
        />
      </Show>
      <View
        class={`relative h-full rounded-full surface-rim transition-layout duration-150 ease-out data-empty:hidden ${props.indeterminate ? "w-1/3 animate-shimmer" : ""} ${props.fillClass ?? FILL[props.tone ?? "accent"]} ${isCritical() ? "bg-danger-strong animate-pulse" : ""}`}
        data-empty={!props.indeterminate && percent() <= 0}
        style={props.indeterminate ? undefined : { width: `${percent()}%` }}
      />
      <Show when={notchFractions().length > 0}>
        <For each={notchFractions()} key={(x) => x}>
          {(x) => (
            <View
              class="absolute inset-y-0 w-px pointer-events-none bg-shade/60"
              style={{ start: `${x()}%` }}
            />
          )}
        </For>
      </Show>
    </View>
  );

  return (
    <Show when={hasHeader()} fallback={track(props.class)}>
      <View class={`flex-col gap-1 w-full ${props.class ?? ""}`}>
        <View class="flex-row items-center justify-between gap-2">
          <Show when={props.showLabel && props.label}>
            <Text class={`text-xs font-medium text-fg-soft ${props.labelClass ?? ""}`}>{props.label}</Text>
          </Show>
          <Show when={props.valueText}>
            <Text class={`ms-auto text-xs font-mono tabular-nums text-fg-muted ${props.valueClass ?? ""}`}>
              {props.valueText}
            </Text>
          </Show>
        </View>
        {track("w-full")}
      </View>
    </Show>
  );
}
