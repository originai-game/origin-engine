import { For, Particles, Show, Text, createEffect, createSignal, formatNumber, packClass, t, untrack, useClock } from "@origingame/engine/ui";
import type { Entity } from "@origingame/engine";
import "./damage-numbers.en.strings.ts";

export interface DamageHit {
  /** Unique per hit (such as `<tick>-<n>`): an id not shown before spawns a number, once. */
  id: string;
  /** The unit hit, by its bits (0 or left out: at). The number stays where the unit stood when it was hit, and shows when the hit killed it. */
  entity?: number;
  /** A world point in world metres, used without an entity: `x y z` text or a vector; missing or unreadable parts are 0. */
  at?: string | { readonly x: number; readonly y: number; readonly z: number };
  /** The damage, shown as the number (a heal's with +, a crit's with !; ignored for a miss, which reads Miss). */
  amount: number;
  /** The number's ink as #rrggbb (empty: its kind's). */
  color?: string;
  /** normal (empty), crit (much larger, gold, tilted, with a burst), heal (green, +), shield, weak (amber) or miss: the pack's look for each (Damage.number.*, Damage.burst.*); any other value is normal. */
  kind?: string;
}

/** A world point as OverheadBar.at takes it: `x y z`, two decimals each. */
export function formatWorldPoint(pos: { readonly x: number; readonly y: number; readonly z: number }): string {
  return `${pos.x.toFixed(2)} ${pos.y.toFixed(2)} ${pos.z.toFixed(2)}`;
}

export interface DamageNumbersProps {
  /** Classes appended to each world-anchored number; there is no layout wrapper. */
  class?: string;
  /** The hits to show, as the game has them now: this tick's, or a list it keeps. Each id is shown once, from when it first appears; a hit the game drops keeps rising until its life ends. */
  hits?: ReadonlyArray<DamageHit>;
  /** Seconds each number stays: at least the pack's rise and fade (Damage.number's animation), which hides it when it ends. Default 1.25. */
  life?: number;
  /** The most numbers shown at once; past it the oldest go. Default 64. */
  max?: number;
}

/** A hit being shown: when it was first seen, on the component's own clock. */
interface Shown {
  readonly hit: DamageHit;
  readonly born: number;
}

/** The kinds the pack dresses (Damage.number.*). */
const KINDS = ["crit", "heal", "shield", "weak", "miss"];

/** A world point given as `x y z` text or a vector, as an anchor takes it; missing or unreadable parts are 0. */
export function readWorldPoint(at: string | { readonly x: number; readonly y: number; readonly z: number } | undefined): [number, number, number] {
  if (at && typeof at === "object") return [at.x, at.y, at.z];
  const parts = (at || "").trim().split(/\s+/).map(Number);
  return [
    Number.isFinite(parts[0]) ? parts[0]! : 0,
    Number.isFinite(parts[1]) ? parts[1]! : 0,
    Number.isFinite(parts[2]) ? parts[2]! : 0,
  ];
}

function formatHit(hit: DamageHit): string {
  if (hit.kind === "miss") return t("hud.damage.miss");
  const num = formatNumber(hit.amount);
  if (hit.kind === "heal") return `+${num}`;
  if (hit.kind === "crit") return `${num}!`;
  return num;
}

/**
 * Shows the player the damage, heals, crits and misses each hit dealt, as
 * numbers rising from where the unit stood or the world point hit, from the
 * hits the game passes. The game only names each hit once: the component
 * keeps a number for `life` seconds of the world's clock and drops it, so no
 * system ages a list. Each is one text node anchored in the world and pinned
 * where the hit landed (it does not follow the unit, and a killing blow's
 * number still shows), in heavy condensed figures inside a thick dark
 * outline that read on a bright sky; it pops in past full size, then rises
 * and fades (the pack's `Damage.number`). Crits are much larger, gold,
 * tilted, marked with a bang and thrown off with a burst of sparks
 * (`Damage.burst.crit`'s emitter); heals are green with a plus; weak hits
 * amber; misses small and quiet. Read only.
 *
 * Also known as: floating damage, damage popups, floating text, combat text, hit numbers, damage text, scrolling combat text.
 */
export function DamageNumbers(props: DamageNumbersProps) {
  const clock = useClock();
  const shown = createSignal<readonly Shown[]>([]);
  // Ids already shown and still in the game's list: never shown twice.
  let seen = new Set<string>();
  let now = 0;
  let tick = -1;
  createEffect(() => {
    const c = clock();
    const hits = props.hits ?? [];
    if (c.tick !== tick) {
      tick = c.tick;
      now += c.dt;
    }
    const life = Math.max(0.05, props.life ?? 1.25);
    const max = Math.max(1, props.max ?? 64);
    const before = untrack(shown);
    let next = before.filter((s) => now - s.born < life);
    const listed = new Set<string>();
    for (const hit of hits) {
      listed.add(hit.id);
      if (seen.has(hit.id)) continue;
      next.push({ hit, born: now });
    }
    if (next.length > max) next = next.slice(next.length - max);
    for (const s of next) listed.add(s.hit.id);
    seen = listed;
    if (next.length !== before.length || next.some((s, i) => s !== before[i])) shown.set(next);
  });
  const anchor = (h: DamageHit) => (h.entity ? (h.entity as Entity) : readWorldPoint(h.at));
  const kind = (h: DamageHit) => (KINDS.includes(h.kind ?? "") ? h.kind : undefined);
  return (
    <For each={shown()} key={(s) => s.hit.id}>
      {(s) => (
        <>
          <Text
            anchor={anchor(s().hit)}
            anchorPin
            declutter="stack"
            class={`-translate-x-1/2 pointer-events-none whitespace-nowrap ${packClass("Damage", "number")} ${kind(s().hit) ? packClass("Damage", "number", kind(s().hit)) : ""} ${props.class ?? ""}`}
            style={{ color: s().hit.color || undefined }}
          >
            {formatHit(s().hit)}
          </Text>
          <Show when={kind(s().hit)}>
            <Particles
              anchor={anchor(s().hit)}
              anchorPin
              class={`pointer-events-none ${packClass("Damage", "burst")} ${packClass("Damage", "burst", kind(s().hit))}`}
              style={{ color: s().hit.color || undefined }}
            />
          </Show>
        </>
      )}
    </For>
  );
}

export const fixtures: Record<string, Partial<DamageNumbersProps>> = {
  default: {"hits":[
    {"id":"1","at":"-1.2 2 0","amount":128},
    {"id":"2","at":"0.2 2.3 0","amount":1240,"kind":"crit"},
    {"id":"3","at":"-0.6 1.4 0","amount":40,"kind":"heal"},
    {"id":"4","at":"1.3 1.7 0","amount":356,"kind":"weak"},
    {"id":"5","at":"0.9 2.8 0","amount":64,"kind":"shield"},
    {"id":"6","at":"-1.8 2.6 0","amount":0,"kind":"miss"},
  ]},
  crit: {"hits":[{"id":"c","at":"0 2 0","amount":98765,"kind":"crit"}]},
  tinted: {"hits":[{"id":"p","at":"0 2 0","amount":77,"color":"#9be15d"},{"id":"f","at":"0.8 2.2 0","amount":212,"color":"#ff8a3d"}]},
};
