import { For, View, createEffect, createSignal, packClass, type Accessor, type UiChild } from "@origingame/engine/ui";

/** Clamps `value / max` to `[0, 1]`, returning `0` when `max <= 0`. */
export function meterShare(value: number, max: number): number {
  return max > 0 ? Math.min(Math.max(value / max, 0), 1) : 0;
}

/**
 * Split damage-drain vs instant-heal trail tracker shared by HUD, boss, and overhead meters:
 * lags the ghost bar when value decreases (or an explicit `ghost > value` is passed) and snaps on heals.
 */
export function useDamageTrail(value: Accessor<number>, explicitGhost?: Accessor<number | undefined>): Accessor<boolean> {
  const lastWasLoss = createSignal(false);
  let prev = value();
  createEffect(() => {
    const cur = value();
    if (cur < prev) lastWasLoss.set(true);
    else if (cur > prev) lastWasLoss.set(false);
    prev = cur;
  });
  return () => {
    const g = explicitGhost?.();
    return lastWasLoss() || (g !== undefined && g > value());
  };
}

/** Uniformly spaced vertical segment ticks rendered inside a meter track. */
export function MeterTicks(props: { cells: number; offset?: string | undefined }): UiChild {
  const count = () => Math.max(Math.ceil(props.cells) - 1, 0);
  return (
    <For each={Array.from({ length: count() }, (_, i) => i)}>
      {(i) => (
        <View
          class={`absolute top-0 bottom-0 ${props.offset ?? ""} ${packClass("Bar", "tick")}`}
          style={{ start: `${((i() + 1) / Math.max(props.cells, 1)) * 100}%` }}
        />
      )}
    </For>
  );
}
