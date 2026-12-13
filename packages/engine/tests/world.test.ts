import { expect, test } from "bun:test";
import { modelWorld, type Experiment, type Playtest, type Trial, type WorldStudy } from "../src/critic.ts";
import { discoverGoal, generation, validateGoals } from "../src/critic/evolution.ts";
import { GameplayTrace } from "../src/node/gameplay.ts";

const scene = { maxTicks: 5, gameplay: { progress: "facts.gold", goal: { target: "facts.gold", atLeast: 30 } } };
const rules = ["mine", "bonus", "mine"].map((target, i) => ({ name: `r${i}`, sets: [{ target, value: i + 1 }] }));
const study: WorldStudy = { resources: ["facts.gold"], rules,
  require: { pair: ["r1", "r0"], metric: "resource:facts.gold", direction: "increase", minimum: 5 } };
const experiment: Experiment = ({ policies, variants, seeds }) => policies.flatMap(p => variants.map(({ name, sets }) => ({
  name, policy: p.name, seeds: seeds.map(seed => {
    const gold = 4 + (sets ?? []).reduce((n, s) => n + Number(s.value), 0) + (sets?.length === 2 ? seed : 0);
    const trace = new GameplayTrace({ ...scene.gameplay, risk: null, maxStallTicks: null });
    trace.sample(0, () => 0);
    trace.sample(5, () => gold);
    return { seed, ok: true, violations: 0, uncovered: 0, numeric: { "facts.gold": gold }, booleans: {}, evidence: {
      hash: "end", execution: "test", anchor: { hash: "start", bundleSha256: "bundle", tick: 1 }, gameplay: trace.report(),
    } };
  }),
})));

test("two-rule evidence excludes conflicts and never averages away a failed seed", () => {
  const report = modelWorld(experiment, scene, [8, 4], [{ name: "p" }], study);
  expect(report.conflicts.map(c => c.pair)).toEqual([["r0", "r2"]]);
  expect(report.samples.map(s => s.effects.map(e => e.delta.progress))).toEqual([[1, 2, 3], [1, 2, 3]]);
  expect(report.samples.map(s => s.interactions[0].residual.progress)).toEqual([8, 4]);
  expect(report.samples.map(s => s.passed)).toEqual([true, false]);
  expect(report.passed).toBe(false);
  expect(() => modelWorld(experiment, scene, [8], [{ name: "p" }], { ...study, require: { ...study.require!, pair: ["r0", "r2"] } })).toThrow("interaction");
});

test("a shorter run cannot establish a resource interaction, and an unrelated anchor is invalid", () => {
  const evaluate = (edit: (trial: Trial) => void) => modelWorld(plan => {
    const rows = experiment(plan);
    edit(rows[1].seeds[0]);
    return rows;
  }, scene, [8], [{ name: "p" }], study);
  expect(evaluate(t => t.evidence.gameplay.metrics.elapsedTicks = 4).passed).toBe(false);
  expect(() => evaluate(t => t.evidence.anchor.hash = "different")).toThrow("anchor");
});

test("discovery rotates measurable gaps and archives only reviewed winners", () => {
  const config = { axis: "mastery", minimum: 0.1, population: 2, rounds: 1, goals: { variety: 2 } } as const;
  const base = { metrics: { depth: 0.25, mastery: 0, variety: 1, tradeoffs: 0 }, attempts: [0, 1, 2].map(m => ({ moves: [m] })),
    winner: { win: true }, rhythm: ["act"] } as Playtest;
  const first = discoverGoal(config, [base], [], false);
  expect(first.goal?.key).toBe("depth");
  expect(discoverGoal(config, [base], [], false, ["depth"]).goal?.key).toBe("variety");
  const next = discoverGoal(config, [base], [{ edits: [], discovery: first, playtests: [{ ...base, rhythm: ["rest"] }] }], false);
  expect(next.goal?.key).toBe("variety");
  expect(next.rhythms).toEqual(["act"]);
  expect(generation(config, [], [], next).objectives[0].minimum).toBe(2);
});

test("a career target searches for attainable challenge, not maximum win rate", () => {
  const config = { axis: "mastery", minimum: 0.1, population: 2, rounds: 1, openEnded: true,
    career: { episodes: 8, memory: 3, exploreEvery: 2 }, targetWinRate: 0.45 } as const;
  const base = { metrics: { depth: 1, mastery: 0, variety: 1, tradeoffs: 0 }, attempts: [{ moves: [0] }],
    history: { earlyWins: 1, lateNovelty: 1, lateWins: 1 }, winner: { win: true }, rhythm: ["act"] } as Playtest;
  expect(validateGoals(config, false)).toEqual({ depth: 0, variety: 0, earlyWins: 0, lateNovelty: 0, challenge: 0 });
  expect(discoverGoal(config, [base], [], false).goal?.key).toBe("challenge");
  base.history!.lateWins = 0.5;
  expect(discoverGoal(config, [base], [], false).goal).toBeUndefined();
});
