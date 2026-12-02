import { og, type World } from "@origingame/engine";
import type { FloatingNumber } from "./kit-support.ts";
import { FINISH_DISTANCE } from "./chunks.ts";

export interface RunnerHudState {
  readonly health: number;
  readonly healthMax: number;
  readonly distance: number;
  readonly finishDistance: number;
  readonly progress: number;
  readonly speed: string;
  readonly score: number;
  readonly bestScore: number;
  readonly coins: number;
  readonly boosting: boolean;
  readonly boostLeft: number;
  readonly boostTotal: number;
  readonly boostKey: string;
  readonly shieldRemaining: number;
  readonly shieldLabel: string;
  readonly magnetRemaining: number;
  readonly magnetLabel: string;
  readonly comboCount: number;
  readonly comboRemaining: number;
  readonly comboState: "idle" | "active";
  readonly hitFlash: string;
  readonly hits: readonly FloatingNumber[];
}

export const INITIAL_HUD: RunnerHudState = {
  health: 3,
  healthMax: 3,
  distance: 0,
  finishDistance: FINISH_DISTANCE,
  progress: 0,
  speed: "7.0",
  score: 0,
  bestScore: 0,
  coins: 0,
  boosting: false,
  boostLeft: 0,
  boostTotal: 3,
  boostKey: "E",
  shieldRemaining: -1,
  shieldLabel: "",
  magnetRemaining: -1,
  magnetLabel: "",
  comboCount: 0,
  comboRemaining: -1,
  comboState: "idle",
  hitFlash: "",
  hits: [],
};

export function runnerHud(world: World) {
  return og.ui.scope(world, "runner").writable<RunnerHudState>("hud", INITIAL_HUD);
}
