import { Icon, Show, Text, View, createEffect, createSignal, formatCompact, formatNumber, packClass, untrack, useClock } from "@origingame/engine/ui";

export interface CounterProps {
  /** The number it shows. */
  value: number;
  /** How it writes the number: grouped (1,234, the default), compact (1.2K) or percent (0 to 1). */
  format?: "grouped" | "compact" | "percent" | undefined;
  /** Digits after the point, for `grouped` and `percent`; `compact` ignores it. Default 0. */
  decimals?: number | undefined;
  /** Optional leading text prefix (e.g. `"$"`, `"×"`). */
  prefix?: string | undefined;
  /** Optional trailing text suffix (e.g. `"g"`, `" XP"`, `" pts"`). */
  suffix?: string | undefined;
  /** Optional leading atlas icon name (e.g. `"coin"`, `"gem"`, `"star"`). */
  icon?: string | undefined;
  /** Float a transient `+N` / `-N` delta readout above the counter for 1.1 s of world time whenever `value` changes. Default false. */
  showDelta?: boolean | undefined;
  /** Optional explicit delta preview (or game-pushed delta) when `showDelta` is set: while it is non-zero it is shown, steadily, instead of the change in `value`; 0 or absent shows the live change. */
  delta?: number | undefined;
  /** Where its first count starts (a score counting up as its screen opens); rolls on the next tick. A number or numeric text; empty or absent starts at `value`. */
  from?: number | string | undefined;
  /** How long a count takes: a number is milliseconds, text is a CSS time (`"0.6s"`); overrides Count.roll's duration. Empty or absent: the pack's. */
  duration?: number | string | undefined;
  /** Classes after its own (its type size and weight). */
  class?: string | undefined;
}

/**
 * Shows the player a number from `value` (a score, gold, a timer's figure) that rolls to each new value, with an optional icon, prefix, suffix and `+N` change.
 * A number that rolls to its value as it changes (`Count.roll`). Supports
 * `prefix`, `suffix`, optional leading `icon`, and a floating `+N`/`-N`
 * delta indicator (`showDelta`) paced on the deterministic world clock.
 *
 * Also known as: score, currency display, gold counter, coin count, number ticker, odometer, points.
 */
export function Counter(props: CounterProps) {
  const clock = useClock();
  const startTick = untrack(clock).tick;
  let rolled = false;
  let prevValue = untrack(() => props.value);
  const liveDelta = createSignal<{ amount: number; expiresAt: number } | null>(null);

  createEffect(() => {
    const next = props.value;
    if (!props.showDelta) {
      prevValue = next;
      liveDelta.set(null);
      return;
    }
    const diff = next - prevValue;
    prevValue = next;
    if (Number.isFinite(diff) && diff !== 0) {
      const c = untrack(clock);
      liveDelta.set({ amount: diff, expiresAt: c.tick * c.dt + 1.1 });
    }
  });

  createEffect(() => {
    const cur = liveDelta();
    if (!cur) return;
    const c = clock();
    if (c.tick * c.dt >= cur.expiresAt) {
      liveDelta.set(null);
    }
  });

  const shown = () => {
    if (!rolled && props.from !== undefined && props.from !== "") {
      if (clock().tick === startTick) {
        const f = Number(props.from);
        if (Number.isFinite(f)) return f;
      } else {
        rolled = true;
      }
    }
    return props.value;
  };
  const formatVal = (v: number) => {
    if (props.format === "percent") return `${formatNumber(v * 100, { decimals: props.decimals ?? 0 })}%`;
    if (props.format === "compact") return formatCompact(v);
    return formatNumber(v, { decimals: props.decimals ?? 0 });
  };
  const text = () => `${props.prefix ?? ""}${formatVal(shown())}${props.suffix ?? ""}`;
  const activeDelta = () => {
    if (!props.showDelta) return 0;
    if (props.delta !== undefined && Number.isFinite(props.delta) && props.delta !== 0) return props.delta;
    return liveDelta()?.amount ?? 0;
  };
  const deltaText = () => {
    const d = activeDelta();
    if (d === 0) return "";
    const sign = d > 0 ? "+" : "−";
    return `${sign}${formatVal(Math.abs(d))}`;
  };
  const durationStyle = () => {
    if (props.duration === undefined || props.duration === "") return undefined;
    const ms = typeof props.duration === "number" ? `${props.duration}ms` : props.duration;
    return { transitionDuration: ms };
  };
  const wrapped = () => Boolean(props.icon || props.showDelta);

  return (
    <Show
      when={wrapped()}
      fallback={
        <Text
          class={`${packClass("Count", "roll")} ${packClass("Counter", "value")} ${props.class ?? ""}`}
          style={durationStyle()}
        >
          {text()}
        </Text>
      }
    >
      <View class={`relative flex-row items-center gap-xs @Layout.content ${props.class ?? ""}`}>
        <Show when={props.icon}>
          <Icon name={props.icon!} class="size-icon shrink-0 text-gold" />
        </Show>
        <Text
          class={`${packClass("Count", "roll")} ${packClass("Counter", "value")}`}
          style={durationStyle()}
        >
          {text()}
        </Text>
        <Show when={activeDelta() !== 0}>
          <Text
            class={`absolute bottom-full end-0 mb-xxs font-display text-base font-bold tabular-nums whitespace-nowrap pointer-events-none animate-float ${activeDelta() > 0 ? "text-success" : "text-danger"}`}
          >
            {deltaText()}
          </Text>
        </Show>
      </View>
    </Show>
  );
}

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<CounterProps>> = {
  default: { value: 12450, class: "text-4xl" },
  currency: { value: 4820, icon: "coin", suffix: "g", showDelta: true, delta: 250, class: "text-lg font-bold" },
  compact: { value: 128400, format: "compact", prefix: "×", showDelta: true, delta: -1200, class: "text-lg font-bold" },
};
