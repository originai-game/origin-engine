import { For, Text, formatNumber, packClass, t } from "@origingame/engine/ui";
import type { Entity } from "@origingame/engine";
import "./damage-numbers.en.strings.ts";

export interface DamageHit {
  id: string;
  /** The unit hit, by its bits (0: at, a world point x y z). */
  entity: number;
  /** A world point x y z without an entity. */
  at: string;
  /** The damage, shown as the number. */
  amount: number;
  /** The number's ink as #rrggbb (empty: its kind's). */
  color?: string;
  /** normal (empty), crit (much larger, gold, tilted), heal (green, +), shield, weak (amber) or miss: the pack's look for each (Damage.number.*). */
  kind?: string;
}

export interface DamageNumbersProps {
  /** Classes appended to each world-anchored number; there is no layout wrapper. */
  class?: string;
  /** The hits: each { id, entity, at, amount, color } kept for the rise's length, id unique per hit, entity the unit by its bits (0: at, a world point x y z), color #rrggbb (empty is white). Each new row spawns one number on the GPU that rises and fades. */
  hits?: ReadonlyArray<DamageHit>;
}

/**
 * Damage numbers over the scene: one Text node per hit and no wrapper, so
 * a battle's thousand numbers stay cheap. Each is anchored at the unit (or
 * the world point), in heavy condensed figures inside a thick dark outline
 * and drop shadow that read on a bright sky; it pops in past full size,
 * then rises and fades (the pack's `Damage.number`, `animate-float`).
 * Crits are much larger, gold, tilted and marked with a bang; heals are
 * green with a plus; weak hits amber; misses small and quiet. Read only.
 */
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
