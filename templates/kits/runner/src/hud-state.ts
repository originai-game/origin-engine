import { og, type World } from "@origingame/engine";
import type { DamageHit } from "@origingame/engine/ui/components/hud/damage-numbers.tsx";

export interface RunnerHudState {
  readonly health: number;
  readonly healthMax: number;
  readonly distance: number;
  readonly finishDistance: number;
  readonly progress: number;
  readonly speed: string;
  readonly score: number;
  readonly coins: number;
  readonly boosting: boolean;
  readonly boostLeft: number;
  readonly boostTotal: number;
  readonly boostKey: string;
  readonly shieldRemaining: number;
  readonly shieldLabel: string;
  readonly hits: readonly DamageHit[];
}

export const INITIAL_HUD: RunnerHudState = {
  health: 3,
  healthMax: 3,
  distance: 0,
  finishDistance: 68,
  progress: 0,
  speed: "6.5",
  score: 0,
  coins: 0,
  boosting: false,
  boostLeft: 0,
  boostTotal: 3,
  boostKey: "E",
  shieldRemaining: -1,
  shieldLabel: "",
  hits: [],
};

export function runnerHud(world: World) {
  return og.ui.scope(world, "runner").writable<RunnerHudState>("hud", INITIAL_HUD);
}
