import { og, type World } from "@origingame/engine";
import type { DamageHit } from "@origingame/engine/ui/components/hud/damage-numbers.tsx";

export interface PlatformerHudState {
  readonly health: number;
  readonly healthMax: number;
  readonly gems: number;
  readonly gemGoal: number;
  readonly jumps: number;
  readonly gateOpen: boolean;
  readonly comboCount: number;
  readonly comboRemaining: number;
  readonly comboState: string;
  /** The dash's cooldown left and whole, in seconds. */
  readonly dashLeft: number;
  readonly dashTotal: number;
  readonly hits: readonly DamageHit[];
}

export function platformerHud(world: World) {
  return og.ui.scope(world, "platformer").writable<PlatformerHudState>("hud", {
    health: 4,
    healthMax: 4,
    gems: 0,
    gemGoal: 3,
    jumps: 0,
    gateOpen: false,
    comboCount: 0,
    comboRemaining: -1,
    comboState: "idle",
    dashLeft: 0,
    dashTotal: 0.8,
    hits: [],
  });
}
