import { og, type World } from "@origingame/engine";
import { sendShell } from "./shell-state.ts";
import { must } from "./kit-support.ts";

export interface KitStat {
  readonly id: string;
  readonly name: string;
  readonly value: number;
  readonly best: boolean;
  readonly format?: string;
  readonly decimals?: number;
}

export interface KitOutcomeState {
  readonly won: boolean;
  readonly title: string;
  readonly grade: string;
  readonly score: number;
  readonly best: number;
  readonly stats: readonly KitStat[];
}

const EMPTY: KitOutcomeState = {
  won: false,
  title: "",
  grade: "",
  score: 0,
  best: 0,
  stats: [],
};

export function kitOutcome(world: World) {
  return og.ui.scope(world, "kit-outcome").writable<KitOutcomeState>("state", EMPTY);
}

/** Record the run's verdict and transition the shell to ResultsScreen or GameOverScreen. */
export function finishKitRun(world: World, outcome: KitOutcomeState) {
  must(kitOutcome(world).set(outcome));
  sendShell(world, "show", outcome.won ? "results" : "game-over");
}
