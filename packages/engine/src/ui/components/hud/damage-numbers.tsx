import { For, Text, formatNumber, packClass, t } from "@origingame/engine/ui";
import type { Entity } from "@origingame/engine";
import "./damage-numbers.en.strings.ts";

export interface DamageHit {
  /** Unique per hit: a new id spawns a number. */
  id: string;
  /** The unit hit, by its bits (0: at, a world point x y z). */
  entity: number;
  /** A world point `x y z` in world metres, used when entity is 0; missing or unreadable parts are 0. */
  at: string;
  /** The damage, shown as the number (a heal's with +, a crit's with !; ignored for a miss, which reads Miss). */
  amount: number;
  /** The number's ink as #rrggbb (empty: its kind's). */
  color?: string;
  /** normal (empty), crit (much larger, gold, tilted), heal (green, +), shield, weak (amber) or miss: the pack's look for each (Damage.number.*); any other value is normal. */
  kind?: string;
}

/** How many ticks a number from pushDamageNumber stays: 38 (about the rise's length at 60 Hz). */
export const DEFAULT_DAMAGE_NUMBER_TTL = 38;

/** A DamageHit a game keeps in its HUD store for a number of ticks: pushDamageNumber adds one, stepDamageNumbers ages them. */
export interface FloatingNumber extends DamageHit {
  /** Ticks left before it is dropped. */
  readonly ttl: number;
}

/** A hit to show: pushDamageNumber's input. */
export interface PushDamageNumberInput {
  /** Unique per hit; left out, `n<tick>-<n>`, the first free one. */
  readonly id?: string;
  /** The unit hit, by its bits (0 or left out: at). */
  readonly entity?: number;
  /** A world point: x y z text, or a vector (formatWorldPoint). */
  readonly at?: string | { readonly x: number; readonly y: number; readonly z: number };
  /** The number. */
  readonly amount: number;
  /** Its ink as #rrggbb. */
  readonly color?: string;
  /** crit, heal, shield, weak or miss (DamageHit.kind). */
  readonly kind?: string;
  /** Ticks it stays (DEFAULT_DAMAGE_NUMBER_TTL; at least 1). */
  readonly ttl?: number;
}

/** A world point as DamageHit.at and OverheadBar.at take it: `x y z`, two decimals each. */
export function formatWorldPoint(pos: { readonly x: number; readonly y: number; readonly z: number }): string {
  return `${pos.x.toFixed(2)} ${pos.y.toFixed(2)} ${pos.z.toFixed(2)}`;
}

/** The list with a hit appended, its id unique (`n<tick>-<n>` when it has none) and its ttl set, keeping the newest `max` (12; at least 1). Pure: a game keeps the list in a store and passes it to DamageNumbers' hits. */
export function pushDamageNumber(
  list: readonly FloatingNumber[],
  hit: PushDamageNumberInput,
  opts?: { readonly max?: number; readonly tick?: number },
): FloatingNumber[] {
  const tick = opts?.tick ?? 0;
  let id = hit.id;
  if (!id) {
    let seq = 0;
    while (list.some((item) => item.id === `n${tick}-${seq}`)) seq++;
    id = `n${tick}-${seq}`;
  }
  const at = typeof hit.at === "string" ? hit.at : hit.at ? formatWorldPoint(hit.at) : "0 0 0";
  const entry: FloatingNumber = {
    id,
    entity: hit.entity ?? 0,
    at,
    amount: hit.amount,
    ...(hit.color !== undefined ? { color: hit.color } : {}),
    ...(hit.kind !== undefined ? { kind: hit.kind } : {}),
    ttl: Math.max(1, hit.ttl ?? DEFAULT_DAMAGE_NUMBER_TTL),
  };
  const max = Math.max(1, opts?.max ?? 12);
  const next = [...list, entry];
  return next.length > max ? next.slice(next.length - max) : next;
}

/** The list aged by `ticks` (1; at least 1), without the numbers whose ttl ran out. Call it once a tick before pushing that tick's hits. */
export function stepDamageNumbers(list: readonly FloatingNumber[], ticks = 1): FloatingNumber[] {
  if (list.length === 0) return [];
  const step = Math.max(1, ticks);
  const out: FloatingNumber[] = [];
  for (const item of list) {
    const ttl = item.ttl - step;
    if (ttl > 0) out.push({ ...item, ttl });
  }
  return out;
}

export interface DamageNumbersProps {
  /** Classes appended to each world-anchored number; there is no layout wrapper. */
  class?: string;
  /** The hits: each { id, entity, at, amount, color } kept for the rise's length, id unique per hit, entity the unit by its bits (0: at, a world point x y z), color #rrggbb (empty is its kind's ink), kind its look. Each new row spawns one number on the GPU that rises and fades. */
  hits?: ReadonlyArray<DamageHit>;
}

/** The kinds the pack dresses (Damage.number.*). */
const KINDS = ["crit", "heal", "shield", "weak", "miss"];

function parsePoint(at: string): [number, number, number] {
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
 * numbers rising from the unit or world point hit, from the game's list of
 * hits. Damage numbers over the scene: one Text node per hit and no wrapper, so
 * a battle's thousand numbers stay cheap. Each is anchored at the unit (or
 * the world point), in heavy condensed figures inside a thick dark outline
 * and drop shadow that read on a bright sky; it pops in past full size,
 * then rises and fades (the pack's `Damage.number`, `animate-float`).
 * Crits are much larger, gold, tilted and marked with a bang; heals are
 * green with a plus; weak hits amber; misses small and quiet. Read only.
 *
 * Also known as: floating damage, damage popups, floating text, combat text, hit numbers, damage text, scrolling combat text.
 */
export function DamageNumbers(props: DamageNumbersProps) {
  return (
    <For each={props.hits ?? []} key={(h) => h.id}>
      {(h) => (
        <Text
          anchor={h().entity ? (h().entity as Entity) : parsePoint(h().at)}
          declutter="stack"
          class={`-translate-x-1/2 pointer-events-none whitespace-nowrap ${packClass("Damage", "number")} ${KINDS.includes(h().kind ?? "") ? packClass("Damage", "number", h().kind) : ""} ${props.class ?? ""}`}
          style={{ color: h().color || undefined }}
        >
          {formatHit(h())}
        </Text>
      )}
    </For>
  );
}

export const fixtures: Record<string, Partial<DamageNumbersProps>> = {
  default: {"hits":[
    {"id":"1","entity":0,"at":"-1.2 2 0","amount":128,"color":""},
    {"id":"2","entity":0,"at":"0.2 2.3 0","amount":1240,"color":"","kind":"crit"},
    {"id":"3","entity":0,"at":"-0.6 1.4 0","amount":40,"color":"","kind":"heal"},
    {"id":"4","entity":0,"at":"1.3 1.7 0","amount":356,"color":"","kind":"weak"},
    {"id":"5","entity":0,"at":"0.9 2.8 0","amount":64,"color":"","kind":"shield"},
    {"id":"6","entity":0,"at":"-1.8 2.6 0","amount":0,"color":"","kind":"miss"},
  ]},
  crit: {"hits":[{"id":"c","entity":0,"at":"0 2 0","amount":98765,"color":"","kind":"crit"}]},
  tinted: {"hits":[{"id":"p","entity":0,"at":"0 2 0","amount":77,"color":"#9be15d"},{"id":"f","entity":0,"at":"0.8 2.2 0","amount":212,"color":"#ff8a3d"}]},
};
