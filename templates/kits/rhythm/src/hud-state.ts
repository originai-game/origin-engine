import { og, type World } from "@origingame/engine";

export interface RhythmLaneButtonState {
  readonly id: string;
  readonly index: number;
  readonly key: string;
  readonly held: boolean;
  readonly flashed: boolean;
}

export interface RhythmTimingHit {
  readonly id: string;
  readonly judgement: string;
  /** Normalized offset from -1 (earliest) through 0 (on beat) to +1 (latest). */
  readonly offset: number;
  /** Normalized age from 0 (fresh) to 1 (fading out). */
  readonly age: number;
  readonly ttl: number;
}

export interface RhythmJudgeCounts {
  readonly perfect: number;
  readonly great: number;
  readonly good: number;
  readonly miss: number;
}

export interface RhythmPresentation {
  readonly elapsed: number;
  readonly duration: number;
  readonly progress: number;
  readonly elapsedText: string;
  readonly durationText: string;
  readonly score: number;
  readonly bestScore: number;
  readonly previousBest: number;
  readonly newBest: boolean;
  readonly accuracyText: string;
  readonly grade: string;
  readonly combo: number;
  readonly maxCombo: number;
  readonly broken: boolean;
  readonly mark: string;
  readonly multiplier: string;
  readonly chainStep: number;
  readonly chainSteps: number;
  readonly chainHit: number;
  readonly judgement: string;
  readonly judgementKey: string;
  readonly timing: string;
  readonly offsetText: string;
  readonly judgeHit: number;
  readonly counts: RhythmJudgeCounts;
  readonly timingHits: readonly RhythmTimingHit[];
  readonly life: number;
  readonly lifeMax: number;
  readonly fever: number;
  readonly feverActive: boolean;
  readonly feverReady: boolean;
  readonly feverKey: string;
  readonly lanes: readonly RhythmLaneButtonState[];
}

export const rhythmHud = (world: World) =>
  og.ui.scope(world, "kit").writable<RhythmPresentation>("rhythm", {
    elapsed: 0,
    duration: 31.0,
    progress: 0,
    elapsedText: "0:00",
    durationText: "0:31",
    score: 0,
    bestScore: 0,
    previousBest: 0,
    newBest: false,
    accuracyText: "100.0%",
    grade: "S",
    combo: 0,
    maxCombo: 0,
    broken: false,
    mark: "",
    multiplier: "×1",
    chainStep: 0,
    chainSteps: 6,
    chainHit: 0,
    judgement: "none",
    judgementKey: "",
    timing: "",
    offsetText: "",
    judgeHit: 0,
    counts: { perfect: 0, great: 0, good: 0, miss: 0 },
    timingHits: [],
    life: 100,
    lifeMax: 100,
    fever: 0,
    feverActive: false,
    feverReady: false,
    feverKey: "Space",
    lanes: ["D", "F", "J", "K"].map((key, index) => ({
      id: `lane-${index}`,
      index,
      key,
      held: false,
      flashed: false,
    })),
  });
