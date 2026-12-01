import { og, type World } from "@origingame/engine";
import type { DamageHit } from "@origingame/engine/ui/components/hud/damage-numbers.tsx";
import { INITIAL_MOVES, TARGET_SCORE } from "./board.ts";

export interface PuzzlePresentation {
  readonly score: number;
  readonly target: number;
  readonly progress: number;
  readonly movesLeft: number;
  readonly movesMax: number;
  readonly comboCount: number;
  readonly comboMultiplier: number;
  readonly comboRemaining: number;
  readonly comboState: "idle" | "active" | "broken";
  readonly shuffled: boolean;
  readonly hits: readonly DamageHit[];
}

const INITIAL: PuzzlePresentation = {
  score: 0,
  target: TARGET_SCORE,
  progress: 0,
  movesLeft: INITIAL_MOVES,
  movesMax: INITIAL_MOVES,
  comboCount: 0,
  comboMultiplier: 1,
  comboRemaining: -1,
  comboState: "idle",
  shuffled: false,
  hits: [],
};

export const puzzleHud = (world: World) =>
  og.ui.scope(world, "kit").writable<PuzzlePresentation>("puzzle", INITIAL);
