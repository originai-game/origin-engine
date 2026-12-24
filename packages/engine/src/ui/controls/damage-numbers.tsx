import type { Entity } from "@origingame/engine";
import { For, Text, createEffect, createSignal, formatNumber, untrack, useClock, usePart } from "@origingame/engine/ui";
import { WorldAnchor } from "./world-anchor";

export interface DamageNumbersProps {
  /** The entity whose health is shown. Changing targets starts a fresh baseline. */
  target: Entity | null | undefined;
  /** Current health. Missing samples and healing never produce a hit. */
  value: number | undefined;
  /** World offset from the hit entity, e.g. [0, 2, 0] above its head. */
  offset?: readonly [number, number, number] | undefined;
  /** Decide which losses deserve emphasis, sampled only on a hit. */
  emphasize?: ((amount: number) => boolean) | undefined;
  /** The skin's part it is drawn with (default `damage`): its pieces are `hit` and `strong` (the hits `emphasize` picks). */
  part?: string | undefined;
  /** Additional classes for all numbers. */
  class?: string | undefined;
}

interface Hit {
  id: number;
  amount: number;
  strong: boolean;
  expires: number;
}

/**
 * Floating damage numbers pinned where each hit landed. Mount once per enemy.
 * Shows net health lost between samples, stacking consecutive hits for one second.
 *
 * ```tsx
 * <DamageNumbers target={enemy} value={hp()?.value} offset={[0, 2, 0]} />
 * ```
 *
 * Also known as: damage popup, floating combat text, hit numbers, damage numbers
 */
export function DamageNumbers(props: DamageNumbersProps) {
  const look = usePart("damage", () => props.part);
  const clock = useClock();
  const hits = createSignal<readonly Hit[]>([]);
  let target: Entity | null | undefined;
  let previous: number | undefined;
  let sequence = 0;
  createEffect(() => {
    const entity = props.target;
    const value = props.value;
    if (entity !== target) {
      target = entity;
      previous = undefined;
      hits.set([]);
    }
    const loss = previous !== undefined && value !== undefined ? previous - value : 0;
    previous = value;
    if (!entity || loss <= 0) return;
    const { tick, dt } = untrack(clock);
    const hit = { id: ++sequence, amount: loss, strong: untrack(() => props.emphasize?.(loss) ?? false), expires: tick * dt + 1 };
    hits.set([...untrack(hits).slice(-7), hit]);
  });
  createEffect(() => {
    const active = hits();
    if (!active.length) return;
    const { tick, dt } = clock();
    const now = tick * dt;
    if (active[0]!.expires <= now) hits.set(active.filter((hit) => hit.expires > now));
  });
  return (
    <For each={hits()} key={(hit) => hit.id}>
      {(hit) => (
        <WorldAnchor target={props.target} offset={props.offset} anchorPin declutter="stack" priority={hit().id} class="-translate-x-1/2 -translate-y-full">
          <Text cue="pop" cueKey={hit().id}
            class={`${look().piece(hit().strong ? "strong" : "hit")} ${props.class ?? ""}`}>
            {`-${formatNumber(hit().amount)}`}
          </Text>
        </WorldAnchor>
      )}
    </For>
  );
}
