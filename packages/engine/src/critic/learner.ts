import type { Playtest } from "./playtest.ts";

/** Simulated learning from terminal feedback, not a forecast of human behavior. */
export type Learner = {
  /** By default plans are independent. actionRules shares credit by decision slot and action,
   * including across successive levels of the same player and protocol in input order. */
  model?: "actionRules";
  episodes: number;
  /** Number of preceding episodes retained for estimating win probabilities. */
  memory: number;
  /** Seek the most uncertain sequence on episode 1 and every N episodes thereafter. */
  exploreEvery: number;
  /** Initial optimism for every plan, strictly between 0 and 1. Defaults to 0.5. */
  priorWin?: number;
  /** Stop after this many consecutive losses. Omit to play the full schedule. */
  quitAfter?: number;
  /** Inclusive gates on each player and seed, scored over episodes actually played. */
  minWinRate?: number;
  maxBrier?: number;
  requireCompletion?: boolean;
};

// Beta prior worth two observations. Uncertainty is the posterior standard deviation of the
// estimated win probability, not variation measured across independent seeds.
type Counts = { visits: number; wins: number };
function belief({ visits, wins }: Counts, priorWin = 0.5) {
  const value = (2 * priorWin + wins) / (2 + visits);
  return { visits, value, uncertainty: Math.sqrt(value * (1 - value) / (3 + visits)) };
}

// Give every planned decision the same terminal feedback, even irrelevant ones.
// The mean of these associations (including mean support and mean uncertainty)
// is a heuristic forecast, not independent evidence or a causal attribution.
function forecast(plan: Counts[], priorWin?: number) {
  if (plan.length === 1) return belief(plan[0], priorWin);
  let visits = 0, value = 0, uncertainty = 0;
  for (const counts of plan) {
    const b = belief(counts, priorWin);
    visits += b.visits;
    value += b.value;
    uncertainty += b.uncertainty;
  }
  return { visits: visits / plan.length, value: value / plan.length, uncertainty: uncertainty / plan.length };
}

type Memory = {
  protocol: string;
  seed: number;
  slots: Map<number, Counts>[];
  history: { plan: Counts[]; win: boolean }[];
  oldest: number;
};

function simulate({ player, seed, attempts, protocol }: Playtest, config: Learner, levels: Map<string, Memory>) {
  const library = attempts.filter(a => a.round === 0);
  const sequences = library.map(a => a.moves);
  if (library.length < 2 || sequences.some(m => !m.length || m.some(i => !Number.isSafeInteger(i) || i < 0)) ||
      new Set(sequences.map(m => JSON.stringify(m))).size !== library.length) throw new Error("expected distinct round 0 sequences");

  const local = config.model === "actionRules";
  const width = sequences[0].length;
  if (local && (!protocol || sequences.some(m => m.length !== width))) throw new Error("expected learner protocol and equal decision counts");
  const previous = levels.get(player);
  const carry = previous && previous.protocol === protocol && previous.slots.length === width && previous.seed !== seed ? previous : undefined;
  const memory: Memory = carry ?? { protocol, seed, history: [], oldest: 0,
    slots: local ? sequences[0].map(() => new Map<number, Counts>()) : [] };
  const transferredFrom = carry?.seed ?? null;
  const counts = sequences.map(moves => local ? moves.map((move, slot) => {
    const rules = memory.slots[slot];
    const counts = rules.get(move) ?? { visits: 0, wins: 0 };
    rules.set(move, counts);
    return counts;
  }) : [{ visits: 0, wins: 0 }]);
  const episodes: {
    episode: number; choice: number; explore: boolean; switched: boolean;
    prediction: ReturnType<typeof belief>; win: boolean; error: number; updated: ReturnType<typeof belief>; losses: number;
    rules?: { slot: number; action: number; prediction: ReturnType<typeof belief>; updated: ReturnType<typeof belief> }[];
  }[] = [];
  let cursor = 0, losses = 0, wins = 0, squaredError = 0;
  for (let i = 0; i < config.episodes; i++) {
    // Break exploration ties in rotating order so short memories don't starve
    // later plans. Exploitation ties favor the first (fallback) action.
    const explore = i % config.exploreEvery === 0;
    const start = explore ? cursor : 0;
    const axis = explore ? "uncertainty" : "value";
    let choice = start, prediction = forecast(counts[start], config.priorWin);
    for (let j = 1; j < counts.length; j++) {
      const index = (start + j) % counts.length, candidate = forecast(counts[index], config.priorWin);
      if (candidate[axis] > prediction[axis]) {
        choice = index;
        prediction = candidate;
      }
    }
    if (explore) cursor = (choice + 1) % counts.length;

    // The only outcome read: after committing to both choice and forecast.
    const win = library[choice].win;
    if (typeof win !== "boolean") throw new Error("invalid learner feedback");
    const error = Number(win) - prediction.value;
    const plan = counts[choice];
    const rules = plan.map((counts, slot) => {
      const prediction = belief(counts, config.priorWin);
      counts.visits++;
      counts.wins += Number(win);
      return { slot, action: sequences[choice][slot], prediction, updated: belief(counts, config.priorWin) };
    });
    wins += Number(win);
    squaredError += error ** 2;
    losses = win ? 0 : losses + 1;
    episodes.push({ episode: i + 1, choice, explore, switched: i > 0 && episodes[i - 1].choice !== choice,
      prediction, win, error, updated: forecast(plan, config.priorWin), losses, ...(local && { rules }) });
    // Report the immediate update, then expire evidence before the next forecast,
    // even when that forecast is on another level with a reordered library.
    const expired = memory.history[memory.oldest];
    if (expired) for (const counts of expired.plan) {
      counts.visits--;
      counts.wins -= Number(expired.win);
    }
    memory.history[memory.oldest] = { plan, win };
    memory.oldest = (memory.oldest + 1) % config.memory;
    if (losses === config.quitAfter) break;
  }
  const quit = episodes.length < config.episodes;
  const winRate = wins / episodes.length, brier = squaredError / episodes.length;
  const failures = [];
  if (winRate < (config.minWinRate ?? 0)) failures.push("minWinRate");
  if (brier > (config.maxBrier ?? 1)) failures.push("maxBrier");
  if (quit && config.requireCompletion) failures.push("requireCompletion");
  if (local) {
    memory.seed = seed;
    levels.set(player, memory);
  }
  return { player, seed, sequences, episodes, quit, winRate, brier, failures, ...(local && { transferredFrom }) };
}

/** One ordered cohort per call. Studio supplies seed-major playtests, not a campaign
 * permutation. Interleaved players have separate memories; a protocol change or
 * repeated adjacent seed starts fresh. Exploration and quitting restart per level.
 * Never concatenate training and holdout: studio evaluates them in separate calls. */
export function learnPlayer(tests: Playtest[], config: Learner) {
  const { episodes, memory, exploreEvery, priorWin, quitAfter, minWinRate, maxBrier, requireCompletion } = config;
  const keys = ["model", "episodes", "memory", "exploreEvery", "priorWin", "quitAfter", "minWinRate", "maxBrier", "requireCompletion"];
  if (!tests.length || Object.keys(config).some(k => !keys.includes(k)) ||
      (config.model !== undefined && config.model !== "actionRules") ||
      ![episodes, memory, exploreEvery].every(Number.isSafeInteger) || episodes < 1 || episodes > 10000 || memory < 1 || exploreEvery < 2 ||
      (priorWin !== undefined && (!Number.isFinite(priorWin) || priorWin <= 0 || priorWin >= 1)) ||
      (quitAfter !== undefined && (!Number.isSafeInteger(quitAfter) || quitAfter < 1)) ||
      [minWinRate, maxBrier].some(v => v !== undefined && (!Number.isFinite(v) || v < 0 || v > 1)) ||
      (requireCompletion !== undefined && typeof requireCompletion !== "boolean")) throw new Error("invalid learner schedule, thresholds or empty playtests");
  const levels = new Map<string, Memory>();
  const players = tests.map(test => simulate(test, config, levels));
  return { passed: players.every(p => !p.failures.length), players,
    model: config.model ? "simulated action rules" as const : "simulated bandit" as const, humanEnjoyment: "unmeasured" as const };
}
