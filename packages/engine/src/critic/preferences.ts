import { createHmac } from "node:crypto";

export type PreferencePair = {
  game: string; player: string; baseline: string; candidate: string;
  /** Candidate minus baseline, in the same units and direction used at ranking time. */
  gains: Record<string, number>;
};

type Side = "A" | "B";
export type PreferenceResponse = {
  id: string; player: string; choice: Side | "tie"; replay: Side | "both" | "neither";
  quitReasons?: Partial<Record<Side, string>>;
};
export type PreferenceSample = { pair: PreferencePair; response: PreferenceResponse };

function validId(value: string) {
  return typeof value === "string" && value.length > 0 && value.trim() === value;
}

/** Keep the study secret and builds server-side. Send only ballot; resolve its
 * opaque A/B tokens to the corresponding builds without exposing build IDs. */
export function assignPreference(pair: PreferencePair, secret: string) {
  const { game, player, baseline, candidate, gains } = pair;
  const metrics = Object.keys(gains).sort();
  if (![game, player, baseline, candidate, secret].every(validId) || baseline === candidate ||
      Array.isArray(gains) || !metrics.length || metrics.some(k => !validId(k) || !Number.isFinite(gains[k]))) {
    throw new Error("invalid preference pair or secret");
  }
  const token = (purpose: string) => createHmac("sha256", secret)
    .update(JSON.stringify([purpose, game, player, baseline, candidate, metrics.map(k => [k, gains[k]])])).digest("hex");
  const builds = token("order")[0] < "8" ? { A: baseline, B: candidate } : { A: candidate, B: baseline };
  return { ballot: { id: token("id"), A: token("A"), B: token("B") }, builds };
}

/** Unblind only after collection. Replay intent and quit notes are separate
 * observations, not votes or features. */
export function readPreference(pair: PreferencePair, response: PreferenceResponse, secret: string) {
  const { ballot, builds } = assignPreference(pair, secret);
  const { id, player, choice, replay, quitReasons } = response;
  if (id !== ballot.id || player !== pair.player || !["A", "B", "tie"].includes(choice) ||
      !["A", "B", "both", "neither"].includes(replay) || (quitReasons !== undefined &&
        (!quitReasons || typeof quitReasons !== "object" || Array.isArray(quitReasons) || Object.entries(quitReasons).some(([side, reason]) =>
          (side !== "A" && side !== "B") || typeof reason !== "string" || !reason.trim())))) {
    throw new Error("invalid or unmatched preference response");
  }
  const role = (side: Side) => builds[side] === pair.candidate ? "candidate" as const : "baseline" as const;
  return { choice: choice === "tie" ? choice : role(choice), replay: replay === "A" || replay === "B" ? role(replay) : replay,
    quitReasons: Object.fromEntries(Object.entries(quitReasons ?? {}).map(([side, reason]) => [role(side as Side), reason])) };
}

type Counts = { responses: number; games: number; players: number; ties: number };
export type PreferenceModel = {
  features: Record<string, { scale: number; weight: number }>;
  training: Counts;
  validation: Counts & {
    /** Both scores use decisive votes only. A neutral prediction earns half credit. */
    accuracy: number; brier: number; chanceAccuracy: number; chanceBrier: number;
    /** Per-score 95% Hoeffding margin assuming independent responses, not clustered players/games. */
    independentMargin95: number;
  };
};

function probability(weights: number[], x: number[]) {
  const score = weights.reduce((sum, w, i) => sum + w * x[i], 0);
  if (!Number.isFinite(score)) throw new Error("invalid preference score");
  return 1 / (1 + Math.exp(-score));
}

/** Paired logistic fit without an intercept: reversing gains reverses the vote.
 * Split by both game and player before fitting. Never tune on validation. */
export function fitPreferences(training: PreferenceSample[], validation: PreferenceSample[], secret: string): PreferenceModel {
  if (!training.length || !validation.length) throw new Error("expected training and validation responses");
  const metrics = Object.keys(training[0].pair.gains).sort();
  const seen = new Set<string>();
  function collect(samples: PreferenceSample[]) {
    const games = new Set<string>(), players = new Set<string>();
    let ties = 0;
    const rows = samples.map(({ pair, response }) => {
      const { choice } = readPreference(pair, response, secret);
      const { game, player, baseline, candidate, gains } = pair;
      const key = JSON.stringify([game, player, ...[baseline, candidate].sort()]);
      if (seen.has(key)) throw new Error("duplicate preference response");
      seen.add(key);
      if (Object.keys(gains).length !== metrics.length || metrics.some(k => !Object.hasOwn(gains, k))) throw new Error("inconsistent preference features");
      games.add(game);
      players.add(player);
      if (choice === "tie") ties++;
      return { x: metrics.map(k => gains[k]), y: choice === "tie" ? 0.5 : Number(choice === "candidate") };
    });
    if (ties === rows.length) throw new Error("expected decisive preference responses");
    return { rows, games, players, counts: { responses: rows.length, games: games.size, players: players.size, ties } };
  }
  const train = collect(training), test = collect(validation);
  if ([...test.games].some(g => train.games.has(g)) || [...test.players].some(p => train.players.has(p))) {
    throw new Error("validation requires unseen games and players");
  }

  const scales = metrics.map((_, i) => train.rows.reduce((max, { x }) => Math.max(max, Math.abs(x[i])), 0) || 1);
  for (const { x } of [...train.rows, ...test.rows]) x.forEach((v, i) => x[i] = v / scales[i]);
  // Full-batch gradient descent with ridge shrinkage for separable votes.
  // Normalized training rows have squared length at most metrics.length.
  let weights = metrics.map(() => 0);
  const ridge = 0.01, step = 1 / (metrics.length / 4 + ridge);
  for (let round = 0; round < 200; round++) {
    const gradient = weights.map(w => ridge * w);
    for (const { x, y } of train.rows) {
      const error = probability(weights, x) - y;
      x.forEach((v, i) => gradient[i] += error * v / train.rows.length);
    }
    weights = weights.map((w, i) => w - step * gradient[i]);
  }
  let correct = 0, loss = 0;
  const n = test.rows.length - test.counts.ties;
  for (const { x, y } of test.rows) {
    if (y === 0.5) continue;
    const p = probability(weights, x);
    correct += p === 0.5 ? 0.5 : Number((p > 0.5) === (y === 1));
    loss += (p - y) ** 2;
  }
  return { features: Object.fromEntries(metrics.map((k, i) => [k, { scale: scales[i], weight: weights[i] }])), training: train.counts,
    validation: { ...test.counts, accuracy: correct / n, brier: loss / n, chanceAccuracy: 0.5, chanceBrier: 0.25,
      independentMargin95: Math.sqrt(Math.log(40) / (2 * n)) } };
}

/** Optional ranking signal, never an acceptance test. Require both held-out
 * point estimates to beat a fair coin; this is not a significance test. */
export function preference(model: PreferenceModel, gains: Record<string, number>): number {
  const { validation: v, features } = model;
  if (!v || ![model.training, v].every(c => c && [c.responses, c.games, c.players, c.ties].every(Number.isSafeInteger) &&
      c.games > 0 && c.players > 0 && c.responses >= Math.max(c.games, c.players) && c.ties >= 0 && c.ties < c.responses) ||
      v.chanceAccuracy !== 0.5 || v.chanceBrier !== 0.25 || !Number.isFinite(v.accuracy) || !Number.isFinite(v.brier) ||
      v.accuracy <= 0.5 || v.accuracy > 1 || v.brier < 0 || v.brier >= 0.25) throw new Error("expected preference validation better than chance");
  const keys = Object.keys(features);
  if (!keys.length || Array.isArray(features) || keys.some(k => !validId(k) || !Object.hasOwn(gains, k) || !Number.isFinite(gains[k]) ||
      !Number.isFinite(features[k]?.weight) || !Number.isFinite(features[k]?.scale) || features[k].scale <= 0)) {
    throw new Error("invalid or missing preference feature");
  }
  return probability(keys.map(k => features[k].weight), keys.map(k => gains[k] / features[k].scale));
}
