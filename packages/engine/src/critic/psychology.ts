import type { Playtest } from "./playtest.ts";
import { readPreference, type PreferenceSample } from "./preferences.ts";

const axes = ["expectation", "frustration", "curiosity", "mastery", "fatigue"] as const;
type Axis = typeof axes[number];
type State = Record<Axis, number>;
type Counts = { responses: number; games: number; players: number; positives: number };
type OutcomeModel<O extends string> = {
  outcome: O;
  intercept: number; weights: State;
  training: Counts;
  validation: Counts & { brier: number; baselineBrier: number };
};
export type ReplayModel = OutcomeModel<"intent" | "return">;
export type QuitModel = OutcomeModel<"quit">;
/** Matched simulated careers for the two builds, supplied by the study owner.
 * The ballot player is the respondent, not the simulated persona. */
export type CareerProfile = Pick<Playtest, "player" | "seed" | "protocol" | "history">;
export type ReplaySample = PreferenceSample & { baseline: CareerProfile; candidate: CareerProfile };
export type ReturnSample = Omit<ReplaySample, "response"> & { returned: { baseline: boolean; candidate: boolean } };
export type QuitSample = Omit<ReplaySample, "response"> & { quit: { baseline: boolean; candidate: boolean } };
export type Psychology = {
  /** Inclusive bounds on the final proxy state of EACH player and seed. */
  min?: Partial<State>; max?: Partial<State>;
  replay?: ReplayModel;
  quit?: QuitModel;
  /** Inclusive per-player, per-seed ceiling. Requires a validated quit model. */
  maxQuitProbability?: number;
};

const unit = (v: number) => Number.isFinite(v) && v >= 0 && v <= 1;

/** Expectation forecasts this episode before observing it (one prior win and
 * loss). Other proxies include this outcome. Smooth disappointment, discovery
 * and repeatable success with one quarter weight on the latest observation.
 * Stagnation accumulates fatigue; discovery or personal bests halve it. */
function trajectory({ history }: CareerProfile) {
  if (!history?.episodes.length) throw new Error("psychology requires career episodes");
  let wins = 0, frustration = 0, curiosity = 0, mastery = 0, fatigue = 0;
  return history.episodes.map(({ episode, win, novel, plateau, explore }, i) => {
    if (episode !== i + 1 || ![win, novel, explore].every(b => typeof b === "boolean") ||
        !Number.isSafeInteger(plateau) || plateau < 0 || plateau > i) throw new Error("invalid career episode");
    const expectation = (1 + wins) / (2 + i);
    frustration += ((win ? 0 : (1 + expectation) / 2) - frustration) / 4;
    curiosity += (Number(novel) - curiosity) / 4;
    mastery += (Number(win && !explore) - mastery) / 4;
    fatigue = plateau ? fatigue + (1 - fatigue) / 8 : fatigue / 2;
    wins += Number(win);
    return { episode, expectation, frustration, curiosity, mastery, fatigue };
  });
}

function probability({ intercept, weights }: Pick<ReplayModel, "intercept" | "weights">, x: State) {
  const score = axes.reduce((s, k) => s + weights[k] * x[k], intercept);
  if (!Number.isFinite(score)) throw new Error("invalid replay score");
  return 1 / (1 + Math.exp(-score));
}

/** Estimate stated replay intent, not return visits. Each ballot contributes
 * two binary labels, including ties, both and neither. Neither gains nor the
 * preference vote enter the fit. Compare against training prevalence only. */
export function fitReplay(training: ReplaySample[], validation: ReplaySample[], secret: string): ReplayModel {
  return fitOutcomes(training, validation, "intent", sample => {
    const { replay } = readPreference(sample.pair, sample.response, secret);
    return { baseline: replay === "both" || replay === "baseline", candidate: replay === "both" || replay === "candidate" };
  });
}

/** Use only fully observed paired follow-up windows, including non-voters. */
export function fitReturns(training: ReturnSample[], validation: ReturnSample[]): ReplayModel {
  return fitOutcomes(training, validation, "return", sample => sample.returned);
}

/** First exposure on each build, independent of votes and later returns. */
export function fitQuits(training: QuitSample[], validation: QuitSample[]): QuitModel {
  return fitOutcomes(training, validation, "quit", sample => sample.quit);
}

function fitOutcomes<T extends Omit<ReplaySample, "response">, O extends ReplayModel["outcome"] | QuitModel["outcome"]>(
  training: T[], validation: T[], outcome: O, labels: (sample: T) => ReturnSample["returned"]): OutcomeModel<O> {
  const seen = new Set<string>();
  function collect(samples: T[]) {
    const games = new Set<string>(), players = new Set<string>();
    const rows = samples.flatMap(sample => {
      const { pair, baseline, candidate } = sample;
      const observed = labels(sample);
      if (typeof observed?.baseline !== "boolean" || typeof observed.candidate !== "boolean") throw new Error("incomplete follow-up");
      const { player, game } = pair;
      if (![player, game, pair.baseline, pair.candidate].every(id => typeof id === "string" && id && id.trim() === id) ||
          pair.baseline === pair.candidate) throw new Error("invalid outcome pair");
      const key = JSON.stringify([player, game, ...[pair.baseline, pair.candidate].sort()]);
      if (seen.has(key)) throw new Error("duplicate replay response");
      seen.add(key);
      games.add(game);
      players.add(player);
      if (baseline.player !== candidate.player || baseline.seed !== candidate.seed || baseline.protocol !== candidate.protocol) {
        throw new Error("unpaired replay careers");
      }
      return (["baseline", "candidate"] as const).map(role => ({
        x: trajectory(role === "baseline" ? baseline : candidate).at(-1)!, y: Number(observed[role]),
      }));
    });
    const positives = rows.reduce((sum, r) => sum + r.y, 0);
    return { games, players, rows, counts: { responses: samples.length, games: games.size, players: players.size, positives } };
  }
  if (!training.length || !validation.length) throw new Error("expected training and validation replay responses");
  const train = collect(training), test = collect(validation);
  if ([...test.games].some(g => train.games.has(g)) || [...test.players].some(p => train.players.has(p))) {
    throw new Error("replay validation requires unseen games and players");
  }
  const rate = train.counts.positives / train.rows.length;
  if (!rate || rate === 1) throw new Error("expected positive and negative replay training labels");
  // Fixed full-batch ridge logistic fit. No validation-based tuning.
  const fit = { intercept: Math.log(rate / (1 - rate)), weights: { expectation: 0, frustration: 0, curiosity: 0, mastery: 0, fatigue: 0 } };
  for (let round = 0; round < 200; round++) {
    const gradient = { ...fit.weights };
    for (const k of axes) gradient[k] *= 0.01;
    let bias = 0;
    for (const { x, y } of train.rows) {
      const error = (probability(fit, x) - y) / train.rows.length;
      bias += error;
      for (const k of axes) gradient[k] += error * x[k];
    }
    fit.intercept -= bias / 2;
    for (const k of axes) fit.weights[k] -= gradient[k] / 2;
  }
  const brier = (predict: (x: State) => number) => test.rows.reduce((s, { x, y }) => s + (predict(x) - y) ** 2, 0) / test.rows.length;
  return { outcome, ...fit, training: train.counts, validation: { ...test.counts, brier: brier(x => probability(fit, x)), baselineBrier: brier(() => rate) } };
}

/** Only expose predictions if held-out Brier loss strictly improves. This is
 * a point estimate, not a significance test; paired responses are correlated. */
function validateOutcome({ training: t, validation: v, weights, intercept, outcome }: ReplayModel | QuitModel) {
  if (![t, v].every(c => c && [c.responses, c.players, c.games, c.positives].every(Number.isSafeInteger) &&
      c.players > 0 && c.games > 0 && c.responses >= Math.max(c.players, c.games) && c.positives >= 0 && c.positives <= 2 * c.responses) ||
      !t.positives || t.positives === 2 * t.responses || !Number.isFinite(intercept) || axes.some(k => !Number.isFinite(weights?.[k])) ||
      !unit(v.brier) || !unit(v.baselineBrier) || v.brier >= v.baselineBrier) throw new Error(`expected ${outcome} validation better than baseline`);
  const rate = t.positives / (2 * t.responses), held = v.positives / (2 * v.responses);
  if (Math.abs(v.baselineBrier - (held * (1 - rate) ** 2 + (1 - held) * rate ** 2)) > 1e-9) throw new Error(`invalid ${outcome} baseline`);
}

export function psychology(playtests: CareerProfile[], config: Psychology) {
  const { min = {}, max = {}, replay, quit, maxQuitProbability } = config;
  if (!playtests.length || Object.keys(config).some(k => !["min", "max", "replay", "quit", "maxQuitProbability"].includes(k)) ||
      (maxQuitProbability !== undefined && (!quit || !unit(maxQuitProbability))) ||
      [min, max].some(bounds => !bounds || typeof bounds !== "object" || Array.isArray(bounds) ||
        Object.entries(bounds).some(([k, v]) => !axes.includes(k as Axis) || !unit(v))) ||
      axes.some(k => (min[k] ?? 0) > (max[k] ?? 1))) throw new Error("invalid psychology thresholds or empty playtests");
  if (replay !== undefined) {
    if (replay.outcome !== "return" && replay.outcome !== "intent") throw new Error("invalid replay outcome");
    validateOutcome(replay);
  }
  if (quit !== undefined) {
    if (quit.outcome !== "quit") throw new Error("invalid quit outcome");
    validateOutcome(quit);
  }
  const failures: { player: string; seed: number; axis: Axis | "quitProbability"; actual: number; bound: "min" | "max"; threshold: number }[] = [];
  const players = playtests.map(p => {
    const { player, seed } = p;
    const episodes = trajectory(p), last = episodes.at(-1)!;
    for (const axis of axes) {
      const actual = last[axis], floor = min[axis], ceiling = max[axis];
      if (floor !== undefined && actual < floor) failures.push({ player, seed, axis, actual, bound: "min", threshold: floor });
      if (ceiling !== undefined && actual > ceiling) failures.push({ player, seed, axis, actual, bound: "max", threshold: ceiling });
    }
    const quitProbability = quit ? probability(quit, last) : null;
    if (maxQuitProbability !== undefined && quitProbability !== null && quitProbability > maxQuitProbability) {
      failures.push({ player, seed, axis: "quitProbability", actual: quitProbability, bound: "max", threshold: maxQuitProbability });
    }
    return { player, seed, episodes, quitProbability, replayIntentProbability: replay?.outcome === "intent" ? probability(replay, last) : null,
      returnProbability: replay?.outcome === "return" ? probability(replay, last) : null };
  });
  return { passed: !failures.length, players, failures, model: "simulated proxies" as const, humanEnjoyment: "unmeasured" as const };
}
