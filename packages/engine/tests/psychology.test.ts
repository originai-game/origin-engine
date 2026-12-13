import { expect, test } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openPanel, fitReturns } from "../src/critic.ts";
import { career } from "../src/critic/career.ts";
import type { Playtest } from "../src/critic/playtest.ts";
import { assignPreference } from "../src/critic/preferences.ts";
import { fitQuits, fitReplay, psychology, type ReplaySample } from "../src/critic/psychology.ts";

function simulated(win: boolean, episodes = 8, second = win): Playtest {
  const attempts = [win, second].map((success, i) => ({ moves: [i], ticks: 2 - i, win: success, progress: 0, risk: 0,
    violations: 0, trajectory: "synthetic", inputs: [], round: 0 }));
  const history = career(attempts, { episodes, memory: 4, exploreEvery: 3 }, 1, 0);
  return { player: "bot", seed: 12, protocol: "schedule", anchor: "start", attempts, history, winner: attempts[1], constant: attempts[0],
    metrics: { depth: 0, variety: 0, tradeoffs: 0, mastery: 0 }, rhythm: [], humanEnjoyment: "unmeasured" };
}

test("future discoveries, aggregate scores and the adaptive winner cannot rewrite the prefix", () => {
  const lost = simulated(false, 4), recovered = simulated(false, 30, true);
  const [a, b] = psychology([lost, recovered], {}).players;
  expect(a.episodes.slice(0, 3)).toEqual(b.episodes.slice(0, 3));
  expect(a.episodes[3].expectation).toBe(1 / 5);
  expect(b.episodes[3].expectation).toBe(1 / 5);
  expect(b.episodes[4].expectation).toBe(2 / 6);
  expect(b.episodes[3].frustration).toBeLessThan(a.episodes[3].frustration);
  expect(b.episodes[3].curiosity).toBeGreaterThan(b.episodes[2].curiosity);
  expect(b.episodes[3].fatigue).toBe(b.episodes[2].fatigue / 2);
  expect(b.episodes[3].mastery).toBe(0);
  expect(b.episodes[4].mastery).toBe(0.25);
  expect(b.replayIntentProbability).toBeNull();
});

test("long careers are bounded, deterministic and independent; final thresholds cannot average away failures", () => {
  const wins = simulated(true, 10000), losses = { ...simulated(false, 10000), seed: 13 };
  const report = psychology([wins, losses], { min: { mastery: 0.25 }, max: { frustration: 0 } });
  expect(report).toMatchObject({ passed: false, humanEnjoyment: "unmeasured", model: "simulated proxies" });
  expect(report.failures.map(f => [f.seed, f.axis, f.bound])).toEqual([[13, "frustration", "max"], [13, "mastery", "min"]]);
  expect(report.players[1]).toEqual(psychology([losses], {}).players[0]);
  for (const { episodes } of report.players) {
    expect(episodes.every(({ episode, ...state }) => episode > 0 && Object.values(state).every(v => v >= 0 && v <= 1))).toBe(true);
  }
  const recovered = simulated(false, 8, true);
  const pass = psychology([recovered], { min: { mastery: 0.25 } });
  expect(pass.passed).toBe(true);
  expect(JSON.parse(JSON.stringify(pass))).toEqual(pass);
});

test("missing careers, invalid chronology and malformed thresholds fail closed", () => {
  const p = simulated(false);
  expect(() => psychology([], {})).toThrow();
  expect(() => psychology([{ ...p, history: undefined }], {})).toThrow("career");
  for (const min of [NaN, -1, 1.1, 0.6]) expect(() => psychology([p], { min: { fatigue: min }, max: { fatigue: 0.5 } })).toThrow("threshold");
  expect(() => psychology([p], JSON.parse('{"max":{"tired":1}}'))).toThrow("threshold");
  p.history!.episodes.reverse();
  expect(() => psychology([p], {})).toThrow("episode");
});

// Synthetic ballots only. Choose the opposite of the replay label.
const secret = "simulation";
function sample(player: string, game: string, intent: "baseline" | "candidate" | "both" | "neither", reverse = false): ReplaySample {
  const pair = { player, game, baseline: "left", candidate: "right", gains: { depth: -100 } };
  const { ballot, builds } = assignPreference(pair, secret);
  const replay = intent === "both" || intent === "neither" ? intent : builds.A === pair[intent] ? "A" : "B";
  return { pair, baseline: simulated(reverse), candidate: simulated(!reverse), response: { player, id: ballot.id, replay,
    choice: replay === "A" ? "B" : replay === "B" ? "A" : "tie" } };
}
const training = [sample("one", "train", "candidate"), sample("two", "train", "baseline", true), sample("three", "train", "neither")];
const validation = [sample("four", "test", "candidate")];

test("replay labels, not votes or validation outcomes, drive the fit; baseline is training prevalence", () => {
  const model = fitReplay(training, validation, secret);
  expect(model.training).toEqual({ responses: 3, players: 3, games: 1, positives: 2 });
  expect(model.validation.baselineBrier).toBeCloseTo(5 / 18);
  const [low, high] = psychology([simulated(false), simulated(true)], { replay: JSON.parse(JSON.stringify(model)) }).players;
  expect(high.replayIntentProbability!).toBeGreaterThan(0.5);
  expect(low.replayIntentProbability!).toBeLessThan(1 / 3);
  expect(model.validation.brier).toBeCloseTo((low.replayIntentProbability! ** 2 + (1 - high.replayIntentProbability!) ** 2) / 2);
  const both = fitReplay(training, [sample("four", "test", "both")], secret);
  expect(both.validation.positives).toBe(2);
  expect(both.validation.baselineBrier).toBeCloseTo(4 / 9);
  const failed = fitReplay(training, [sample("four", "test", "baseline")], secret);
  expect(failed.weights).toEqual(model.weights);
  expect(failed.intercept).toBe(model.intercept);
  expect(() => psychology([simulated(true)], { replay: failed })).toThrow("baseline");
  for (const patch of [{ baselineBrier: 1 }, { brier: model.validation.baselineBrier }, { brier: NaN }]) {
    expect(() => psychology([simulated(true)], { replay: { ...model, validation: { ...model.validation, ...patch } } })).toThrow("baseline");
  }
});

test("reject leakage by respondent or game, duplicate or unmatched responses and missing replay evidence", () => {
  for (const row of [sample("one", "test", "both"), sample("four", "train", "candidate")]) {
    expect(() => fitReplay(training, [row], secret)).toThrow("unseen");
  }
  expect(() => fitReplay([...training, training[0]], validation, secret)).toThrow("duplicate");
  expect(() => fitReplay(training, validation, "wrong")).toThrow("unmatched");
  expect(() => fitReplay(training, [], secret)).toThrow("validation");
  expect(() => fitReplay([training[2]], validation, secret)).toThrow("labels");
  const row = sample("four", "test", "candidate");
  row.baseline.seed++;
  expect(() => fitReplay(training, [row], secret)).toThrow("unpaired");
  expect(() => fitReplay(training, [{ ...row, response: JSON.parse(JSON.stringify({ ...row.response, replay: undefined })) }], secret)).toThrow("response");
});

test("a second session predicts observed returns separately from stated replay intent", () => {
  const returned = { baseline: false, candidate: true };
  const train = { ...sample("a", "train", "baseline"), returned };
  const test = { ...sample("b", "test", "baseline"), returned };
  const replay = fitReturns([train], [test]);
  const [low, high] = psychology([test.baseline, test.candidate], { replay }).players;
  expect(high.replayIntentProbability).toBeNull();
  expect(high.returnProbability!).toBeGreaterThan(0.5);
  expect(low.returnProbability!).toBeLessThan(0.5);
  expect(() => fitReturns([train], [{ ...test, returned: JSON.parse('{}') }])).toThrow("follow-up");
});

test("quit risk needs a distinct validated outcome and its optional ceiling vetoes individual careers", () => {
  const labels = { baseline: true, candidate: false };
  const train = { ...sample("one", "train", "both"), quit: labels };
  const held = { ...sample("two", "test", "neither"), quit: labels };
  const quit = fitQuits([train], [held]);
  const profiles = [held.baseline, { ...held.candidate, seed: 13 }];
  expect(psychology(profiles, {}).players[0].quitProbability).toBeNull();
  const report = psychology(profiles, { quit, maxQuitProbability: 0.5 });
  expect(report.passed).toBe(false);
  expect(report.failures).toEqual([{ player: "bot", seed: 12, axis: "quitProbability", bound: "max", threshold: 0.5,
    actual: report.players[0].quitProbability! }]);
  expect(report.players[1].quitProbability!).toBeLessThan(0.5);
  expect(psychology(profiles, { quit, maxQuitProbability: report.players[0].quitProbability! }).passed).toBe(true);
  expect(() => psychology(profiles, { maxQuitProbability: 0 })).toThrow("threshold");
  for (const maxQuitProbability of [NaN, -1, 1.1]) expect(() => psychology(profiles, { quit, maxQuitProbability })).toThrow("threshold");
  const failed = fitQuits([train], [{ ...held, quit: { baseline: false, candidate: true } }]);
  expect(() => psychology(profiles, { quit: failed })).toThrow("baseline");
  expect(() => psychology(profiles, { quit: { ...quit, intercept: Infinity } })).toThrow();
  expect(() => psychology(profiles, { quit: JSON.parse(JSON.stringify({ ...quit, outcome: "return" })) })).toThrow("outcome");
  for (const pair of [{ ...held.pair, player: "one" }, { ...held.pair, game: "train" }]) {
    expect(() => fitQuits([train], [{ ...held, pair }])).toThrow("unseen");
  }
  expect(() => fitQuits([train], [{ ...held, quit: JSON.parse('{}') }])).toThrow("follow-up");
});

test("blind panel persists consented pairs, excludes immature windows and never exports synthetic models", async () => {
  const dir = mkdtempSync(join(tmpdir(), "panel-"));
  const config = { file: join(dir, "study.sqlite"), secret, source: "synthetic" as const,
    validationGames: ["test"], minimumPlayers: 1, windowMs: 100 };
  let panel = await openPanel(config);
  try {
    for (const [player, game] of [["one", "train"], ["two", "test"], ["abstained", "test"]]) {
      const pair = sample(player, game, "candidate");
      expect(() => panel.enroll(pair, false)).toThrow("consent");
      const ballot = panel.enroll(pair, true);
      const { id, A, B } = ballot;
      expect(Object.keys(ballot).sort()).toEqual(["A", "B", "id"]);
      expect(panel.enroll(pair, true)).toEqual(ballot);
      expect(() => panel.resolve("stranger", id, A)).toThrow();
      const candidate = panel.resolve(player, id, A) === pair.pair.candidate ? "A" : "B";
      const baseline = candidate === "A" ? "B" : "A";
      const answer = { id, choice: candidate, replay: baseline } as const;
      const first = { session: "intro", token: ballot[baseline], started: 1, ended: 10, outcome: "quit" as const };
      panel.played(player, id, first);
      panel.played(player, id, first);
      expect(() => panel.played(player, id, { ...first, ended: 11 })).toThrow("duplicate");
      expect(() => panel.respond(player, answer)).toThrow("exposures");
      panel.played(player, id, { session: "second", token: ballot[candidate], started: 12, ended: 20, outcome: "completed" });
      if (player !== "abstained") {
        panel.respond(player, answer);
        expect(() => panel.respond(player, answer)).toThrow("one answer");
      }
      panel.played(player, id, { session: "late", token: ballot[baseline], started: 120, ended: 125, outcome: "completed" });
      panel.played(player, id, { session: "again", token: ballot[candidate], started: 90, ended: 120, outcome: "completed" });
    }
    expect(() => panel.enroll(sample("one", "test", "candidate"), true)).toThrow("leakage");
    const changed = sample("other", "train", "baseline");
    changed.pair.gains = { variety: 3 };
    expect(() => panel.enroll(changed, true)).toThrow("features");
    expect(panel.report(119).totals.followed).toBe(0);
    panel.close();
    panel = await openPanel(config);
    const report = panel.report(125);
    expect(report.totals).toEqual({ enrolled: 3, paired: 3, followed: 3, answers: 2, ties: 0,
      baseline: { played: 3, quit: 3, preferred: 0, intent: 2, returned: 0 },
      candidate: { played: 3, quit: 0, preferred: 2, intent: 0, returned: 3 } });
    for (const result of [report.actual, report.replay, report.preferences, report.quit]) expect(result).toMatchObject({ reason: "synthetic", model: null });
    expect(report.signals).toEqual({});
    expect(panel.withdraw("one")).toBe(1);
    expect(panel.report(125).preferences.model).toBeNull();
    expect(panel.report(125).totals.enrolled).toBe(2);
    await expect(openPanel({ ...config, source: "human" })).rejects.toThrow("contract");
  } finally { panel.close(); rmSync(dir, { recursive: true, force: true }); }
});
