import { For, Effect, Show, Text, createEffect, createSignal, formatNumber, packClass, t, untrack, useClock } from "@origingame/engine/ui";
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
  /** normal (empty), crit (much larger, gold, tilted, with a burst of light and sparks), heal (green, +), shield, weak (amber) or miss: the pack's look for each (Damage.number.*, Damage.fill.*, Damage.burst.*); any other value is normal. */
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
  /** Seconds each number stays: at least the pack's longest throw (Damage.throw.*), which hides it when it ends. Default 1.5. */
  life?: number;
  /** A hit of at least this much is heavy: drawn larger, with a larger burst. Left out, none is. */
  heavy?: number;
  /** The most numbers shown at once; past it the oldest go. Default 64. */
  max?: number;
  /** Aggregate rapid hits on the same entity and kind within 0.35 s into one growing total. Default false. */
  aggregate?: boolean;
  /** World distance (in metres) where numbers draw at 1× scale; 0 disables distance scaling. Default 14. */
  scaleAt?: number;
}

/** A hit being shown: when it was first seen, on the component's own clock, plus simultaneous-hit vertical stacking index. */
interface Shown {
  readonly hit: DamageHit;
  readonly born: number;
  readonly stack: number;
  readonly rev: number;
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

/** Which way a hit's number is thrown (Damage.throw.*): a crit's and a miss's own, the others spread by their ids. */
function thrown(hit: DamageHit): string {
  if (hit.kind === "crit" || hit.kind === "miss") return hit.kind;
  let h = 0;
  for (let i = 0; i < hit.id.length; i++) h = (h * 31 + hit.id.charCodeAt(i)) >>> 0;
  return ["up", "left", "right"][h % 3]!;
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
 * numbers thrown from where the unit stood or the world point hit, from the
 * hits the game passes. The game only names each hit once: the component
 * keeps a number for `life` seconds and drops it, so no system ages a list.
 * Each number is pinned where the hit landed (it does not follow the unit,
 * and a killing blow's still shows): heavy condensed figures filled from
 * bright at the top to their kind's colour, inside a thick dark outline.
 * It bursts in past its size, is thrown up and to a side so several at one
 * point spread, and falls away fading (the pack's `Damage.throw`). Under
 * it the hit throws its kind's burst at the point (`Damage.burst`, the
 * emitter or composed effect the pack names): white streaks for a hit; a
 * flash, a shock ring, streaks and falling gold sparks for a crit; rising
 * green motes for a heal; a ring and blue shards for a shield; a flash and
 * amber streaks for a weakness; nothing for a miss. A
 * hit of at least `heavy` is larger. Read only.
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
    const life = Math.max(0.05, props.life ?? 1.5);
    const max = Math.max(1, props.max ?? 64);
    const aggregate = props.aggregate === true;
    const before = untrack(shown);
    let next = before.filter((s) => now - s.born < life);
    const listed = new Set<string>();
    const targetKey = (h: DamageHit) => (h.entity ? `e:${h.entity}` : `p:${readWorldPoint(h.at).map((n) => Math.round(n * 4)).join(",")}`);
    for (const hit of hits) {
      listed.add(hit.id);
      if (seen.has(hit.id)) continue;
      if (aggregate && hit.kind !== "miss") {
        const key = targetKey(hit);
        const k = hit.kind ?? "";
        const idx = next.findIndex((s) => targetKey(s.hit) === key && (s.hit.kind ?? "") === k && now - s.born <= 0.35);
        if (idx >= 0) {
          const prev = next[idx]!;
          next = next.slice();
          const nextColor = hit.color ?? prev.hit.color;
          next[idx] = {
            hit: { ...prev.hit, amount: prev.hit.amount + hit.amount, ...(nextColor !== undefined ? { color: nextColor } : {}) },
            born: now,
            stack: prev.stack,
            rev: prev.rev + 1,
          };
          continue;
        }
      }
      const key = targetKey(hit);
      const recentSameTarget = next.filter((s) => targetKey(s.hit) === key && now - s.born <= 0.25).length;
      next.push({ hit, born: now, stack: Math.min(recentSameTarget, 5), rev: 0 });
    }
    if (next.length > max) next = next.slice(next.length - max);
    for (const s of next) listed.add(s.hit.id);
    seen = listed;
    if (next.length !== before.length || next.some((s, i) => s !== before[i])) shown.set(next);
  });
  const anchor = (h: DamageHit) => (h.entity ? (h.entity as Entity) : readWorldPoint(h.at));
  const look = (h: DamageHit) => (KINDS.includes(h.kind ?? "") ? h.kind! : "normal");
  const heavy = (h: DamageHit) => props.heavy !== undefined && h.kind !== "miss" && Math.abs(h.amount) >= props.heavy;
  const scaleAt = () => props.scaleAt ?? 14;
  return (
    <For each={shown()} key={(s) => s.hit.id}>
      {(s) => {
        const stackLift = () => (s().stack > 0 ? ([0, s().stack * 0.42, 0] as const) : undefined);
        return (
          <>
            <Effect
              anchor={anchor(s().hit)}
              lift={stackLift()}
              anchorPin
              unit={(look(s().hit) === "crit" ? 1 : 0.6) * (heavy(s().hit) ? 1.3 : 1)}
              class={`pointer-events-none ${packClass("Damage", "burst")} ${packClass("Damage", "burst", look(s().hit))}`}
              style={{ color: s().hit.color || undefined }}
            />
            <Text
              anchor={anchor(s().hit)}
              lift={stackLift()}
              anchorPin
              scaleAt={scaleAt()}
              scaleMin={0.65}
              scaleMax={1.45}
              cue={s().rev > 0 ? "pop" : undefined}
              cueKey={s().rev > 0 ? s().rev : undefined}
              data-heavy={heavy(s().hit)}
              class={`-translate-x-1/2 -translate-y-1/2 pointer-events-none whitespace-nowrap ${packClass("Damage", "number")} ${packClass("Damage", "number", look(s().hit))} ${s().hit.color ? "" : `${packClass("Damage", "fill")} ${packClass("Damage", "fill", look(s().hit))}`} ${packClass("Damage", "throw", thrown(s().hit))} ${props.class ?? ""}`}
              style={{ color: s().hit.color || undefined }}
            >
              {formatHit(s().hit)}
            </Text>
          </>
        );
      }}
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
  heavy: {"heavy":1000,"hits":[{"id":"a","at":"-0.8 2 0","amount":2400},{"id":"b","at":"0.9 2.1 0","amount":180},{"id":"c","at":"0 1.2 0","amount":5200,"kind":"weak"}]},
  tinted: {"hits":[{"id":"p","at":"0 2 0","amount":77,"color":"#9be15d"},{"id":"f","at":"0.8 2.2 0","amount":212,"color":"#ff8a3d"}]},
};
