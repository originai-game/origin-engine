import { expect, test } from "bun:test";
import { learnPlayer, type Learner } from "../src/critic/learner.ts";
import type { Playtest } from "../src/critic/playtest.ts";

const schedule: Learner = { episodes: 6, memory: 6, exploreEvery: 3 };

function simulated(...results: boolean[]): Playtest {
  const attempts = results.map((win, i) => ({ moves: [0, i], win, round: 0, ticks: 2, progress: 0, risk: 0,
    violations: 0, trajectory: "synthetic", inputs: [] }));
  const winner = { ...attempts[0], round: 1, moves: [1, 1], win: true };
  return { player: "bot", seed: 12, protocol: "fixed", anchor: "start", attempts: [...attempts, winner],
    history: undefined, winner, constant: attempts[0], metrics: { depth: 0, variety: 0, tradeoffs: 0, mastery: 0 },
    rhythm: [], humanEnjoyment: "unmeasured" };
}

test("only selected round zero outcomes are read, once per episode, even with an adaptive winner", () => {
  const p = simulated(true, false, true);
  const reads: number[] = [];
  for (const [i, attempt] of p.attempts.entries()) {
    const win = attempt.win;
    Object.defineProperty(attempt, "win", { get() { reads.push(i); return win; } });
  }
  for (const key of ["winner", "constant", "metrics", "history", "rhythm"]) {
    Object.defineProperty(p, key, { get() { throw new Error(`read ${key}`); } });
  }
  const { sequences, episodes } = learnPlayer([p], schedule).players[0];
  expect(sequences).toEqual([[0, 0], [0, 1], [0, 2]]);
  expect(reads).toEqual([0, 0, 0, 1, 0, 0]);
  expect(episodes.map(e => e.choice)).toEqual(reads);
  expect(episodes[3]).toMatchObject({ explore: true, switched: true, prediction: { visits: 0, value: 0.5 } });
  expect(episodes[4]).toMatchObject({ explore: false, switched: true, prediction: { visits: 3, value: 0.8 } });
  reads.length = 0;
  for (const attempt of p.attempts) for (const key of ["progress", "ticks", "risk", "violations", "trajectory", "inputs"]) {
    Object.defineProperty(attempt, key, { get() { throw new Error(`read ${key}`); } });
  }
  const rules = learnPlayer([p], { ...schedule, model: "actionRules" }).players[0];
  expect(reads).toEqual(rules.episodes.map(e => e.choice));
  expect(reads).not.toContain(3);
});

test("changing a future outcome cannot change the prefix or that episode's prediction", () => {
  const [a, b] = learnPlayer([simulated(true, false), simulated(true, true)], schedule).players;
  expect(a.episodes.slice(0, 3)).toEqual(b.episodes.slice(0, 3));
  expect(a.episodes[3].prediction).toEqual(b.episodes[3].prediction);
  expect(a.episodes[3].updated.value).toBe(1 / 3);
  expect(b.episodes[3].updated.value).toBe(2 / 3);
  expect(a.episodes[1].prediction).toEqual(a.episodes[0].updated);
  expect(a.episodes[1].prediction.uncertainty).toBeLessThan(a.episodes[0].prediction.uncertainty);
});

test("an optimistic mistake changes the greedy plan; Brier uses forecasts, not updated beliefs", () => {
  const config = { ...schedule, episodes: 3, priorWin: 0.75 };
  const { episodes, brier } = learnPlayer([simulated(false, true)], config).players[0];
  expect(episodes[0]).toMatchObject({ prediction: { value: 0.75 }, win: false, error: -0.75, updated: { value: 0.5 } });
  expect(episodes[1]).toMatchObject({ choice: 1, explore: false, switched: true, win: true, losses: 0 });
  expect(episodes[2].prediction.value).toBe(2.5 / 3);
  expect(brier).toBeCloseTo((0.75 ** 2 + 0.25 ** 2 + (1 / 6) ** 2) / 3);
});

test("expired observations restore the prior; exploration rotates among equally uncertain plans", () => {
  const p = simulated(true, false, false);
  const { episodes } = learnPlayer([p], { ...schedule, memory: 1, exploreEvery: 2 }).players[0];
  expect(episodes.map(e => e.choice)).toEqual([0, 0, 1, 0, 2, 0]);
  expect(episodes[3].prediction).toEqual(episodes[0].prediction);
  expect(episodes[5].prediction).toEqual(episodes[0].prediction);
});

test("quitting truncates evidence; gates apply independently and do not drive decisions", () => {
  const good = simulated(true, true), bad = { ...simulated(false, false, true), seed: 13 };
  const config = { ...schedule, quitAfter: 2, minWinRate: 0.5, maxBrier: 0.2, requireCompletion: true };
  const report = learnPlayer([good, bad], config);
  expect(report).toMatchObject({ passed: false, model: "simulated bandit", humanEnjoyment: "unmeasured" });
  expect(report.players[0].failures).toEqual([]);
  expect(report.players[1]).toMatchObject({ quit: true, winRate: 0, brier: 0.25, failures: ["minWinRate", "maxBrier", "requireCompletion"] });
  expect(report.players[1].episodes).toHaveLength(2);
  const alone = learnPlayer([bad], { ...schedule, quitAfter: 2, minWinRate: 0, maxBrier: 0.25 });
  expect(alone.passed).toBe(true);
  expect(alone.players[0].episodes).toEqual(report.players[1].episodes);
  expect(JSON.parse(JSON.stringify(report))).toEqual(learnPlayer([good, bad], config));
});

test("reject empty studies, ambiguous libraries, invalid feedback, schedules and gates", () => {
  expect(() => learnPlayer([], schedule)).toThrow();
  expect(() => learnPlayer([simulated(true)], schedule)).toThrow("round 0");
  const p = simulated(false, true);
  for (const patch of [{ episodes: 10001 }, { memory: 0 }, { exploreEvery: 1 }, { quitAfter: 1.5 }, { priorWin: 1 },
    { maxBrier: NaN }, { minWinRate: -1 }, { typo: true }]) {
    expect(() => learnPlayer([p], { ...schedule, ...patch })).toThrow("learner");
  }
  Object.defineProperty(p.attempts[0], "win", { value: 1 });
  expect(() => learnPlayer([p], schedule)).toThrow("feedback");
  p.attempts[1].moves = [0, 0];
  expect(() => learnPlayer([p], schedule)).toThrow("distinct");
});

const local: Learner = { ...schedule, model: "actionRules" };

test("a loss blames an irrelevant first move, biases an unseen plan and is corrected by a win", () => {
  const p = simulated(false, true);
  const report = learnPlayer([p], local);
  expect(report.model).toBe("simulated action rules");
  const [loss, win, repeat] = report.players[0].episodes;
  expect(loss.rules?.[0]).toMatchObject({ slot: 0, action: 0, updated: { value: 1 / 3 } });
  expect(win.choice).toBe(1);
  expect(win.prediction.value).toBeCloseTo((1 / 3 + 0.5) / 2);
  expect(win.rules?.[0].prediction).toEqual(loss.rules?.[0].updated);
  expect(win.rules?.[0].updated.value).toBe(0.5);
  expect(win.rules?.[1]).toMatchObject({ action: 1, prediction: { visits: 0 }, updated: { value: 2 / 3 } });
  expect(repeat.prediction).toEqual(win.updated);
  expect(learnPlayer([simulated(false, false)], local).players[0].episodes[1].prediction).toEqual(win.prediction);
});

test("shared blame changes greedy choice relative to independent plans", () => {
  const p = simulated(false, false, true);
  p.attempts[2].moves = [1, 1];
  expect(learnPlayer([p], schedule).players[0].episodes[1].choice).toBe(1);
  expect(learnPlayer([p], local).players[0].episodes[1].choice).toBe(2);
});

test("seed-major transfer follows the player, not the plan index, and expires across levels", () => {
  const config = { ...local, episodes: 1, memory: 1 };
  const first = simulated(true, false), other = { ...simulated(false, true), player: "other" };
  const next = { ...simulated(false, true), seed: 7 };
  next.attempts[0].moves = [1, 0];
  const last = { ...simulated(true, false), seed: 8 };
  last.attempts[0].moves = [0, 2];
  const cohort = [first, other, next, last];
  const report = learnPlayer(cohort, config);
  expect(report.players.map(p => p.transferredFrom)).toEqual([null, null, 12, 7]);
  const inherited = report.players[2].episodes[0];
  expect(inherited.choice).toBe(0);
  expect(inherited.rules?.[1].prediction.value).toBe(2 / 3);
  expect(inherited.prediction.value).toBeCloseTo((0.5 + 2 / 3) / 2);
  expect(report.players[3].episodes[0].prediction.visits).toBe(0);
  expect(JSON.parse(JSON.stringify(report))).toEqual(learnPlayer(cohort, config));
  // Studio replays training and starts holdout with a separate call and the same config.
  const cold = learnPlayer([next], config).players[0];
  expect(cold.episodes[0].prediction.value).toBe(0.5);
  expect(learnPlayer([{ ...first, protocol: "different" }, next], config).players[1]).toEqual(cold);
  expect(learnPlayer([{ ...first, seed: next.seed }, next], config).players[1]).toEqual(cold);
});

test("action rules stop updating on quit and reject ambiguous decision slots or models", () => {
  const p = simulated(false, false);
  const config = { ...local, quitAfter: 2, requireCompletion: true };
  const report = learnPlayer([p], config);
  expect(report.players[0]).toMatchObject({ quit: true, failures: ["requireCompletion"] });
  expect(report.players[0].episodes).toHaveLength(2);
  expect(report.players[0].brier).toBeCloseTo((0.25 + (5 / 12) ** 2) / 2);
  expect(() => learnPlayer([p], { ...local, model: "unknown" } as unknown as Learner)).toThrow("learner");
  p.attempts[1].moves.pop();
  expect(() => learnPlayer([p], local)).toThrow("decision");
});
