import { expect, test } from "bun:test";
import type { Playtest } from "../src/critic/playtest.ts";
import { evaluateCampaign, planCampaign, type Campaign } from "../src/critic/society.ts";

const config: Campaign = {
  population: [
    { player: "steady", weight: 3, memory: 3, exploreEvery: 2 },
    { player: "restless", weight: 1, memory: 0, exploreEvery: 2 },
  ],
  targets: [0, 0.75], tolerance: 0, retries: 2, maxLosses: 4, maxRepeats: 4, maxDropout: 0,
  startingBalance: 1, rewardBudget: 5, maxReward: 3, unlocks: [],
};

function level(seed: number, first: boolean, second: boolean): Playtest[] {
  return config.population.map(({ player }) => {
    const attempts = [first, second, true].map((win, i) => ({
      moves: [i, i], round: i === 2 ? 1 : 0, win, progress: Number(win), ticks: i + 1, violations: 0, risk: 0, inputs: [], trajectory: "t",
    }));
    return { seed, player, protocol: player, attempts, winner: attempts[2], constant: attempts[0], anchor: "a", history: undefined,
      metrics: { depth: 0, mastery: 0, variety: 0, tradeoffs: 0 }, rhythm: [], humanEnjoyment: "unmeasured" };
  });
}

const training = [...level(99, false, true), ...level(7, true, false)];

test("weighted first tries depend on individual memory and transfer, not knowledge of the new level", () => {
  const result = planCampaign(training, config);
  expect(result.passed).toBe(true);
  expect(result.plan.order).toEqual([1, 0]);
  expect(result.stages.map(s => s.challenge)).toEqual([0, 0.75]);
  expect(result.cohorts.map(c => c.attempts.map(a => a.choice))).toEqual([[0, 0, 1], [0, 1]]);
  expect(JSON.parse(JSON.stringify(result))).toEqual(planCampaign(training, config));
  const unseen = [...level(5, true, false), ...level(3, false, true)];
  const replay = evaluateCampaign(unseen, config, result.plan);
  expect(replay.stages.map(s => s.seed)).toEqual([3, 5]);
  expect(replay.passed).toBe(false);
  expect(planCampaign(unseen, config).passed).toBe(true);
});

test("a learned second choice transfers after a retry; adaptive victories cannot rescue fixed losses", () => {
  const hard = [...level(1, false, true), ...level(2, false, true)];
  const result = planCampaign(hard, { ...config, targets: [1, 0.25] });
  expect(result.passed).toBe(true);
  expect(result.cohorts[0].attempts.map(a => a.choice)).toEqual([0, 0, 1, 1]);
  const stuck = level(8, false, false);
  const retry = { ...config, targets: [1] };
  const exhausted = planCampaign(stuck, retry);
  expect(exhausted.passed).toBe(false);
  expect(exhausted.cohorts.map(c => [c.stop, c.attempts.length])).toEqual([["retries", 3], ["retries", 3]]);
  expect(planCampaign(stuck, { ...retry, maxLosses: 1 }).cohorts[0].stop).toBe("losses");
  const repeated = planCampaign(training, { ...config, maxRepeats: 1 });
  expect(repeated.cohorts[0].stop).toBe("repetition");
  expect(repeated.dropout).toBe(0.75);
  expect(repeated.humanDropout).toBe("unmeasured");
});

test("unlock deadlines consume earlier clears only; frozen rewards cannot be moved or spent twice", () => {
  const rows = [9, 7, 4].flatMap(seed => level(seed, true, true));
  const economy = { ...config, targets: [0, 0, 0], unlocks: [
    { name: "gate", price: 4, requires: [1], before: 0 },
    { name: "map", price: 2, requires: [2], before: 1 },
  ] };
  const result = planCampaign(rows, economy);
  expect(result.passed).toBe(true);
  expect(result.plan).toEqual({ order: [2, 1, 0], rewards: [2, 3, 0], unlocks: [{ name: "map", stage: 1 }, { name: "gate", stage: 2 }] });
  const short = planCampaign(rows, { ...economy, rewardBudget: 4 });
  expect(short.passed).toBe(false);
  expect(short.failures).toContain("economic softlock at stage 2");
  const frozen = evaluateCampaign(rows, economy, { ...result.plan, rewards: [2, 2, 1] });
  expect(frozen.cohorts[0].stop).toBe("locked");
  expect(frozen.stages[2].challenge).toBeNull();
  expect(() => evaluateCampaign(rows, economy, { ...result.plan, rewards: [3, 3, 0] })).toThrow("invalid campaign plan");
  const cycle = { ...economy, unlocks: [...economy.unlocks, { name: "key", price: 0, requires: [0], before: 2 }] };
  expect(planCampaign(rows, cycle).passed).toBe(false);
});

test("only entrants count toward later challenges; dropout is still weighted against the original population", () => {
  const rows = [...level(8, true, false), ...level(2, true, false)];
  rows[1].attempts[0].win = false;
  const thresholds = { ...config, targets: [0.25, 0], maxDropout: 0.25, retries: 0 };
  const result = planCampaign(rows, thresholds);
  expect(result.passed).toBe(true);
  expect(result.dropout).toBe(0.25);
  expect(result.stages[1].reach).toBe(0.75);
  expect(result.stages[1].challenge).toBe(0);
  expect(evaluateCampaign(rows, { ...thresholds, maxDropout: 0 }, result.plan).failures).toEqual(["population dropout"]);
});

test("safety and speed preferences diverge only after trying both routes", () => {
  const rows = [1, 2, 3, 4].flatMap(seed => level(seed, true, true));
  for (const row of rows) row.attempts[0].risk = 2;
  const population = config.population.map((p, i) => ({ ...p, memory: 4, prefer: i ? "safety" as const : "speed" as const }));
  const report = planCampaign(rows, { ...config, population, targets: [0, 0, 0, 0] });
  expect(report.cohorts.map(c => c.attempts.map(a => a.choice))).toEqual([[0, 0, 1, 0], [0, 0, 1, 1]]);
});

test("reject incomplete or incompatible libraries and malformed campaigns", () => {
  expect(() => planCampaign(training.slice(1), config)).toThrow("unmatched");
  expect(() => planCampaign(training, { ...config, targets: [0, NaN] })).toThrow("invalid campaign");
  const rows = structuredClone(training);
  rows[0].attempts[0].moves[0] = 1;
  expect(() => planCampaign(rows, config)).toThrow("unmatched");
});
