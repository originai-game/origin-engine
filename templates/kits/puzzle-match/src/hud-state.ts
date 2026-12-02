import { og, defineEvent, str, type World } from "@origingame/engine";
import { must, type FloatingNumber } from "./kit-support.ts";
import { INITIAL_ICE_SLOTS, INITIAL_MOVES, STAR_MAX_SCORE, TARGET_SCORE } from "./board.ts";

export const PuzzleUiEvent = defineEvent("PuzzleUiEvent", {
  action: str(32),
  value: str(32),
});

export function sendPuzzleUi(world: World, action: string, value: string): void {
  must(og.input.intent(world, PuzzleUiEvent, { action, value }));
}

export interface PuzzlePresentation {
  readonly score: number;
  readonly bestScore: number;
  readonly target: number;
  readonly starMax: number;
  readonly progress: number;
  readonly movesLeft: number;
  readonly movesMax: number;
  readonly iceLeft: number;
  readonly iceTotal: number;
  readonly shuffled: boolean;
  readonly armedBooster: string;
  readonly hammerCount: number;
  readonly shuffleCount: number;
  readonly canUseBooster: boolean;
}

export interface PuzzleFxPresentation {
  readonly comboCount: number;
  readonly comboMultiplier: number;
  readonly comboRemaining: number;
  readonly comboState: "idle" | "active" | "broken";
  readonly hits: readonly FloatingNumber[];
}

const INITIAL: PuzzlePresentation = {
  score: 0,
  bestScore: 0,
  target: TARGET_SCORE,
  starMax: STAR_MAX_SCORE,
  progress: 0,
  movesLeft: INITIAL_MOVES,
  movesMax: INITIAL_MOVES,
  iceLeft: INITIAL_ICE_SLOTS.length,
  iceTotal: INITIAL_ICE_SLOTS.length,
  shuffled: false,
  armedBooster: "",
  hammerCount: 1,
  shuffleCount: 1,
  canUseBooster: true,
};

const INITIAL_FX: PuzzleFxPresentation = {
  comboCount: 0,
  comboMultiplier: 1,
  comboRemaining: -1,
  comboState: "idle",
  hits: [],
};

export const puzzleHud = (world: World) =>
  og.ui.scope(world, "kit").writable<PuzzlePresentation>("puzzle", INITIAL);

export const puzzleFxHud = (world: World) =>
  og.ui.scope(world, "kit").writable<PuzzleFxPresentation>("puzzle-fx", INITIAL_FX);
