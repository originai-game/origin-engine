import { expect, test } from "bun:test";
import { adaptivePlay, compareLab, planLab, runLab, type Experiment } from "../src/critic.ts";
import { GameplayTrace } from "../src/node/gameplay.ts";

const scene = { maxTicks: 3, gameplay: { progress: "facts.fruit", goal: { target: "facts.fruit", atLeast: 3 } } };
const player = { name: "gardener", visible: [], intent: "harvest", memory: 2, reactionTicks: 0, everyTicks: 1,
  actions: ["grow", "pick"].map(key => ({ key, label: key, duration: 1 })) };

function game(shortcutCost?: number): Experiment {
  return ({ policies, seeds }) => policies.map(({ name, inputs }) => ({ name: "control", policy: name, seeds: seeds.map(seed => {
    const keys = inputs!.filter(k => k.down).map(k => k.key);
    const trace = new GameplayTrace({ ...scene.gameplay, risk: null, maxStallTicks: null });
    trace.sample(0, () => 0);
    let energy = 6, charge = 0;
    for (const [i, key] of keys.entries()) {
      const short = shortcutCost !== undefined && charge === 1 && key === "pick";
      const harvest = short || charge === 2 && key === "pick";
      if (short) energy -= shortcutCost!;
      if (key === "grow") { charge++; energy--; } else charge = 0;
      if (trace.sample(i + 1, () => harvest ? 3 : 0)) break;
    }
    return { seed, ok: true, violations: 0, uncovered: 0, numeric: { "facts.energy": energy }, booleans: {}, evidence: {
      hash: "end", execution: "test", trajectory: keys.join(), anchor: { hash: "start", bundleSha256: "test", tick: 0 }, gameplay: trace.report(),
    } };
  }) }));
}

const training = adaptivePlay(game(), scene, 3, player, 1);
const plan = planLab(scene, [player], [training], { budget: 8, resources: { "facts.energy": "more" }, preserveFrontier: true });

test("a faster route can invalidate an old strategy even when its inputs still win", () => {
  const before = runLab(game(), plan, [5, 7]);
  const free = compareLab(before, runLab(game(0), plan, [5, 7]));
  expect(free.passed).toBe(false);
  expect(free.cases[0].after).toMatchObject({ choices: 1, monopoly: true });
  expect(free.cases[0].counterexample?.after).toMatchObject({ ticks: 3, balances: [4], win: true });
  const paid = compareLab(before, runLab(game(2), plan, [5, 7]));
  expect(paid.passed).toBe(true);
  expect(paid.cases[0].alternatives.map(r => [r.ticks, ...r.balances])).toEqual([[3, 4], [2, 3]]);
});

test("paired schedules cannot change across builds, and one failing seed vetoes a design", () => {
  const before = runLab(game(), plan, [5, 7]);
  const mixed = runLab(game(2), plan, [5, 7]);
  mixed.samples[1] = runLab(game(0), plan, [7]).samples[0];
  expect(compareLab(before, mixed).cases.map(c => c.passed)).toEqual([true, false]);
  expect(compareLab(before, mixed).passed).toBe(false);
  mixed.samples.reverse();
  expect(() => compareLab(before, mixed)).toThrow("unpaired");
  const changed = structuredClone(plan);
  const snapshot = runLab(game(), changed, [5]);
  changed.lab.preserveFrontier = false;
  expect(() => compareLab(snapshot, runLab(game(0), changed, [5]))).toThrow("unpaired");
  const missing: Experiment = request => {
    const rows = game()(request);
    rows[1].seeds[0].numeric = {};
    return rows;
  };
  expect(() => runLab(missing, plan, [7])).toThrow("balance");
});
