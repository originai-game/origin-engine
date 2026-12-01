import { og, type World } from "@origingame/engine";

export interface RhythmLaneButtonState {
  readonly id: string;
  readonly index: number;
  readonly key: string;
  readonly held: boolean;
  readonly flashed: boolean;
}

export interface RhythmPresentation {
  readonly elapsed: number;
  readonly duration: number;
  readonly progress: number;
  readonly elapsedText: string;
  readonly durationText: string;
  readonly score: number;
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
    duration: 9.75,
    progress: 0,
    elapsedText: "0.0s",
    durationText: "9.8s",
    score: 0,
    accuracyText: "100%",
    grade: "S",
    combo: 0,
    maxCombo: 0,
    broken: false,
    mark: "",
    multiplier: "×1",
    chainStep: 0,
    chainSteps: 4,
    chainHit: 0,
    judgement: "none",
    judgementKey: "",
    timing: "",
    offsetText: "",
    judgeHit: 0,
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
