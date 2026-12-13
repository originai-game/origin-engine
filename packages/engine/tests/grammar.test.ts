import { expect, test } from "bun:test";
import { composeMechanics, replayMechanic, type Grammar } from "../src/critic/grammar.ts";

const grammar: Grammar = {
  actions: ["weave", "release"],
  resources: {
    "facts.thread": { initial: 15, min: 3, max: 20 },
    "facts.silk": { initial: -2, min: -5, max: 8 },
    loom: { initial: 7, min: 7, max: 7 },
  },
  triggers: [{ kind: "streak", count: 2 }, { kind: "bank", count: 2 }],
  costs: [{ resource: "facts.thread", amount: 3 }],
  cooldowns: [2],
  rewards: [{ resource: "facts.silk", amount: 5 }],
  events: ["spun"],
};

test("ordered action pairs and triggers yield distinct, replayable JSON witnesses", () => {
  const candidates = composeMechanics({ ...grammar, events: ["spun", "spun"] });
  expect(candidates).toHaveLength(4);
  expect(JSON.stringify(candidates)).toBe(JSON.stringify(composeMechanics(grammar)));
  expect(composeMechanics({ ...grammar, maxCandidates: 3 })).toEqual(candidates.slice(0, 3));
  expect(candidates[0].witness).toEqual(["weave", "weave", "release"]);
  expect(candidates[1].witness).toEqual(["release", "release", "weave"]);
  for (const candidate of candidates) {
    const copy = JSON.parse(JSON.stringify(candidate));
    expect(replayMechanic(copy, copy.witness)).toEqual(candidate.predicted);
    expect(candidate.predicted).toEqual({
      resources: { "facts.thread": 9, "facts.silk": 3, loom: 7 },
      delta: { "facts.thread": -6, "facts.silk": 5, loom: 0 },
      charge: 0, remaining: 2, events: [{ step: 2, event: "spun" }],
    });
    expect(replayMechanic(copy, copy.witness.reverse()).events).toEqual([]);
  }
});

test("only banked payments survive interruptions; neither refunds or pays on a premature finish", () => {
  const [streak, , bank] = composeMechanics(grammar);
  for (const interrupt of [null, "other", "release"]) {
    const inputs = ["weave", interrupt, "weave", "release"];
    expect(replayMechanic(streak, inputs)).toEqual({
      resources: { "facts.thread": 9, "facts.silk": -2, loom: 7 },
      delta: { "facts.thread": -6, "facts.silk": 0, loom: 0 },
      events: [], charge: 0, remaining: 0,
    });
    expect(replayMechanic(bank, inputs).events).toEqual([{ step: 3, event: "spun" }]);
  }
});

test("cooldown consumes exactly the next two periods, including idle, then both limits are inclusive", () => {
  const [candidate] = composeMechanics(grammar);
  const blocked = [...candidate.witness, null, "weave"];
  expect(replayMechanic(candidate, blocked)).toEqual({ ...candidate.predicted, remaining: 0 });
  const twice = [...blocked, ...candidate.witness];
  const result = replayMechanic(candidate, [...twice, null, null, ...candidate.witness]);
  expect(result.resources).toEqual({ "facts.thread": 3, "facts.silk": 8, loom: 7 });
  expect(result.events).toEqual([{ step: 2, event: "spun" }, { step: 7, event: "spun" }]);
});

test("discard unreachable, over-budget, zero-price and self-funding combinations without clipping", () => {
  const mixed = composeMechanics({ ...grammar, maxSteps: 3,
    triggers: [{ kind: "bank", count: 3 }, ...grammar.triggers],
    costs: [0, 7, 3].map(amount => ({ resource: "facts.thread", amount })),
    rewards: [{ resource: "facts.thread", amount: 8 }, ...[0, 11, 5].map(amount => ({ resource: "facts.silk", amount }))],
  });
  expect(mixed).toEqual(composeMechanics(grammar));
  expect(composeMechanics({ ...grammar, maxSteps: 2 })).toEqual([]);
  expect(composeMechanics({ ...grammar, costs: [{ resource: "loom", amount: 1 }] })).toEqual([]);
});

test("reject invalid domains and excessive search or replay even with no possible payout", () => {
  for (const override of [
    { actions: ["x", "x"] }, { cooldowns: [-1] }, { maxCandidates: Infinity },
    { costs: [{ resource: "missing", amount: 3 }] }, { rewards: [{ resource: "loom", amount: NaN }] },
    { resources: { ...grammar.resources, loom: { min: 0, initial: 3, max: 2 } } },
    { maxSteps: 2, events: Array<string>(5000).fill("no") },
  ]) expect(() => composeMechanics({ ...grammar, ...override })).toThrow();
  const [candidate] = composeMechanics(grammar);
  expect(() => replayMechanic(candidate, Array<null>(1025).fill(null))).toThrow();
  candidate.rule.cost.amount = 0;
  expect(() => replayMechanic(candidate, candidate.witness)).toThrow();
});
