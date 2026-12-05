import { For, Icon, Particles, Show, Text, View, createEffect, createSignal, packClass, untrack, useClock } from "@origingame/engine/ui";
import type { Entity } from "@origingame/engine";
import { readWorldPoint } from "./damage-numbers";

export interface CollectItem {
  /** Unique per pickup (such as `<tick>-<n>`): an id not shown before sets one flying, once. */
  id: string;
  /** The unit it leaves, by its bits (0 or left out: at). It starts where the unit stood, and still flies when the unit is gone. */
  entity?: number;
  /** A world point in world metres, used without an entity: `x y z` text or a vector. */
  at?: string | { readonly x: number; readonly y: number; readonly z: number };
  /** A UI node's name it leaves instead of the world (a reward tile, a chest's button): wins over entity and at. */
  from?: string;
  /** An icon of the atlas; empty is none. */
  icon?: string;
  /** Short text beside or in place of the icon (+25); empty is none. */
  label?: string;
}

export interface CollectProps {
  /** Classes appended to each flying pickup; there is no layout wrapper. */
  class?: string;
  /** The pickups to set flying, as the game has them now: this tick's, or a list it keeps. Each id flies once, from when it first appears. */
  items?: ReadonlyArray<CollectItem>;
  /** The name of the UI node they fly to (a counter's `name`). Without such a node they rest where they start. */
  target?: string;
  /** Seconds a flight takes. Default 0.55. */
  time?: number;
  /** Px the path rises above the straight line at its middle (negative dips). Default 90. */
  arc?: number;
  /** Seconds between the starts of pickups that appear together, so a pile leaves as a stream. Default 0.05. */
  stagger?: number;
  /** A pickup reached the target: count it here, so the counter rises as each lands. */
  onArrive?: (item: CollectItem) => void;
}

/** Seconds a landing's burst is kept: as long as the pack's particles live. */
const LAND_LIFE = 1.5;

/** A pickup in flight: how long it rests before it leaves. */
interface Flying {
  readonly item: CollectItem;
  readonly delay: number;
}

/**
 * Carries what the player just gained to where it is counted: each pickup
 * pops in where it lay in the world (or on the UI node that gave it), rests
 * a beat, then flies along an arc to the counter named by `target`, leaving
 * a trail of the pack's particles (`Collect.trail`), bursts where it lands
 * (`Collect.land`) and reports its landing so the game adds it to the
 * count as it arrives. The game names each pickup
 * once; the component keeps it until it lands. A pickup that leaves the
 * world is pinned where it started, so it still flies when its unit is
 * gone. Pickups that appear together leave one after another. Reduced
 * motion skips the path: each lands on time without flying. Read only.
 *
 * Also known as: coin fly, loot fly, currency fly, collect animation, pickup magnet, fly to counter, reward fly.
 */
export function Collect(props: CollectProps) {
  const flying = createSignal<readonly Flying[]>([]);
  // Ids already set flying and still in the game's list: never twice.
  let seen = new Set<string>();
  createEffect(() => {
    const items = props.items ?? [];
    const stagger = Math.max(0, props.stagger ?? 0.05);
    const before = untrack(flying);
    const next = [...before];
    const listed = new Set<string>();
    let fresh = 0;
    for (const item of items) {
      listed.add(item.id);
      if (seen.has(item.id)) continue;
      next.push({ item, delay: 0.12 + stagger * fresh++ });
    }
    for (const f of next) listed.add(f.item.id);
    seen = listed;
    if (fresh > 0) flying.set(next);
  });
  // The bursts of pickups that landed, each kept while its particles live.
  const clock = useClock();
  const landed = createSignal<readonly { readonly id: string; readonly at: number }[]>([]);
  let now = 0;
  let tick = -1;
  createEffect(() => {
    const c = clock();
    if (c.tick === tick) return;
    tick = c.tick;
    now += c.dt;
    const before = untrack(landed);
    const next = before.filter((l) => now - l.at < LAND_LIFE);
    if (next.length !== before.length) landed.set(next);
  });
  const land = (f: Flying) => {
    flying.set(untrack(flying).filter((x) => x !== f));
    landed.set([...untrack(landed), { id: f.item.id, at: now }]);
    props.onArrive?.(f.item);
  };
  const anchor = (i: CollectItem) => i.from || (i.entity ? (i.entity as Entity) : readWorldPoint(i.at));
  return (
    <>
    <For each={landed()} key={(l) => l.id}>
      {() => <Particles anchor={props.target} lift={[0.5, 0.5, 0]} unit={0.45} class={`pointer-events-none ${packClass("Collect", "land")}`} />}
    </For>
    <For each={flying()} key={(f) => f.item.id}>
      {(f) => (
        <View
          anchor={anchor(f().item)}
          anchorPin
          flyTo={props.target}
          flyTime={props.time ?? 0.55}
          flyDelay={f().delay}
          flyArc={props.arc ?? 90}
          onArrive={() => land(f())}
          class={`flex-row items-center gap-x-1 -translate-x-1/2 -translate-y-1/2 pointer-events-none whitespace-nowrap ${packClass("Collect", "token")} ${props.class ?? ""}`}
        >
          <Particles class={`absolute left-1/2 top-1/2 ${packClass("Collect", "trail")}`} />
          <Show when={f().item.icon}>
            <Icon class={packClass("Collect", "icon")} name={f().item.icon} />
          </Show>
          <Show when={f().item.label}>
            <Text>{f().item.label}</Text>
          </Show>
        </View>
      )}
    </For>
    </>
  );
}

export const fixtures: Record<string, Partial<CollectProps>> = {
  default: {"target":"collect-counter","items":[
    {"id":"1","at":"1.6 0.6 0","icon":"coin","label":"+25"},
    {"id":"2","at":"1.9 0.9 0","icon":"coin"},
    {"id":"3","at":"1.3 0.8 0","icon":"gem","label":"+1"},
    {"id":"4","at":"2.2 0.5 0","icon":"coin"},
    {"id":"5","at":"1.7 1.2 0","icon":"coin"},
  ]},
  slow: {"time":1.4,"arc":160,"stagger":0.15},
};
