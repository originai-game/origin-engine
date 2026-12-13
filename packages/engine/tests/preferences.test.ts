import { expect, test } from "bun:test";
import { assignPreference, fitPreferences, preference, readPreference, type PreferencePair, type PreferenceSample } from "../src/critic/preferences.ts";

// Synthetic ballots only. No human observations or calibrated model ship with Designer.
const secret = "synthetic study";
const pair: PreferencePair = { game: "test-game", player: "test-player", baseline: "control-build", candidate: "variant-build",
  gains: { depth: 0.25, variety: -100 } };

function synthetic(p: PreferencePair, vote: "baseline" | "candidate" | "tie"): PreferenceSample {
  const { ballot, builds } = assignPreference(p, secret);
  const choice = vote === "tie" ? "tie" : builds.A === p[vote] ? "A" : "B";
  return { pair: p, response: { id: ballot.id, player: p.player, choice, replay: "neither" } };
}

test("opaque assignments are reproducible, vary by player and unblind each answer independently", () => {
  const orders = new Set<string>();
  for (let i = 0; i < 32; i++) {
    const p = { ...pair, player: `synthetic-${i}` };
    const { ballot, builds } = assignPreference(p, secret);
    expect(assignPreference({ ...p, gains: { variety: -100, depth: 0.25 } }, secret)).toEqual({ ballot, builds });
    expect(Object.keys(ballot).sort()).toEqual(["A", "B", "id"]);
    expect(new Set(Object.values(ballot)).size).toBe(3);
    for (const token of Object.values(ballot)) expect(token).toMatch(/^[a-f0-9]{64}$/);
    orders.add(builds.A);
    const { response } = synthetic(p, "candidate");
    const other = response.choice === "A" ? "B" : "A";
    expect(readPreference(p, { ...response, replay: other, quitReasons: { [other]: "synthetic reason" } }, secret))
      .toEqual({ choice: "candidate", replay: "baseline", quitReasons: { baseline: "synthetic reason" } });
  }
  expect(orders.size).toBe(2);
});

test("reject invalid pairs, reassigned ballots and malformed answers", () => {
  const { response } = synthetic(pair, "tie");
  expect(readPreference(pair, response, secret).choice).toBe("tie");
  for (const patch of [{ player: " " }, { candidate: pair.baseline }, { gains: {} }, { gains: { depth: NaN } }]) {
    expect(() => assignPreference({ ...pair, ...patch }, secret)).toThrow("pair");
  }
  for (const patch of [{ candidate: "different" }, { game: "different" }, { gains: { depth: 1 } }]) {
    expect(() => readPreference({ ...pair, ...patch }, response, secret)).toThrow("unmatched");
  }
  for (const patch of [{ player: "other" }, { id: "other" }, { choice: "baseline" }, { replay: "tie" }, { replay: null },
    { quitReasons: { A: " " } }, { quitReasons: { C: "test" } }, { quitReasons: [] }]) {
    expect(() => readPreference(pair, JSON.parse(JSON.stringify({ ...response, ...patch })), secret)).toThrow("response");
  }
});

const reversed = { variety: 100, depth: -0.25 };
const training = [synthetic(pair, "candidate"), synthetic({ ...pair, player: "second", gains: reversed }, "baseline"),
  synthetic({ ...pair, player: "third" }, "tie")];
const unseen = { ...pair, game: "unseen", player: "fourth", gains: { depth: 0.5, variety: -200 } };
const validation = [synthetic(unseen, "candidate"), synthetic({ ...unseen, player: "fifth", gains: reversed }, "baseline"),
  synthetic({ ...unseen, player: "sixth" }, "tie")];

test("training-only scales, symmetric predictions and decisive held-out scores survive JSON", () => {
  const model = fitPreferences(training, validation, secret);
  expect(model.training).toEqual({ games: 1, players: 3, responses: 3, ties: 1 });
  expect(model.features.depth.scale).toBe(0.25);
  expect(model.features.variety.scale).toBe(100);
  expect(model.validation).toMatchObject({ games: 1, players: 3, responses: 3, ties: 1, accuracy: 1, chanceAccuracy: 0.5, chanceBrier: 0.25 });
  expect(model.validation.independentMargin95).toBeCloseTo(Math.sqrt(Math.log(40) / 4));
  const p = preference(JSON.parse(JSON.stringify(model)), pair.gains);
  expect(p).toBeGreaterThan(0.5);
  expect(preference(model, reversed)).toBeCloseTo(1 - p);
  expect(preference(model, { variety: 0, depth: 0 })).toBe(0.5);
  expect(model.validation.brier).toBeCloseTo(((1 - preference(model, unseen.gains)) ** 2 + (1 - p) ** 2) / 2);
});

test("exclude duplicate votes, leakage along either axis and unusable samples", () => {
  for (const patch of [{ player: pair.player }, { game: pair.game }]) {
    expect(() => fitPreferences(training, [synthetic({ ...unseen, ...patch }, "candidate")], secret)).toThrow("unseen");
  }
  expect(() => fitPreferences([...training, training[0]], validation, secret)).toThrow("duplicate");
  expect(() => fitPreferences(training, [], secret)).toThrow("validation");
  expect(() => fitPreferences(training, [synthetic(unseen, "tie")], secret)).toThrow("decisive");
  expect(() => fitPreferences(training, [synthetic({ ...unseen, gains: { depth: 1 } }, "candidate")], secret)).toThrow("features");
});

test("ranking refuses missing features, invalid evidence and either score failing to beat chance", () => {
  const model = fitPreferences(training, validation, secret);
  expect(() => preference(model, { depth: 1 })).toThrow("feature");
  expect(() => preference(model, { ...reversed, depth: Infinity })).toThrow("feature");
  const failed = fitPreferences(training, [synthetic(unseen, "baseline")], secret);
  expect(failed.features).toEqual(model.features);
  expect(failed.validation.accuracy).toBe(0);
  expect(() => preference(failed, pair.gains)).toThrow("chance");
  for (const patch of [{ responses: 0 }, { ties: 3 }, { accuracy: 0.5 }, { brier: 0.25 }, { brier: NaN }]) {
    expect(() => preference({ ...model, validation: { ...model.validation, ...patch } }, pair.gains)).toThrow("chance");
  }
  expect(() => preference(JSON.parse(JSON.stringify({ features: model.features })), pair.gains)).toThrow("validation");
});
