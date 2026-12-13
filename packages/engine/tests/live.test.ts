import { expect, test } from "bun:test";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { career } from "../src/critic/career.ts";
import { openLivePanel, openPanel, seasonComparison, type LivePanel } from "../src/critic.ts";

const history = career([0, 1].map(i => ({ moves: [i], ticks: 1, risk: 0, progress: 0, win: !!i, violations: 0 })),
  { episodes: 4, memory: 2, exploreEvery: 2 }, 1, 0);
const profile = { history, seed: 1, player: "bot", protocol: "synthetic" };
function study(playersPerGame: number): LivePanel<string> {
  return { file: ":memory:", secret: "simulation", source: "synthetic", windowMs: 100, minimumPlayers: 1,
    validationGames: ["holdout"], playersPerGame,
    comparisons: [{ pair: { game: "demo", baseline: "left", candidate: "right", gains: { depth: 1 } }, baseline: profile, candidate: profile }],
    authorize: player => player ? { player, consent: true } : null };
}

test("a season ballot binds the selected training career to its exact parent and child", async () => {
  const epoch = { parent: "previous", identity: "verified", gains: { mastery: 0.25 }, winners: [], reason: "accepted", proposals: 2,
    edits: [{ name: "grow", file: "src/main.ts", offset: 0, before: "1", after: "2" }],
    comparisons: [{ baseline: profile, candidate: profile }] };
  expect(() => seasonComparison("demo", epoch, "bot", 2)).toThrow("career pair");
  expect(() => seasonComparison("demo", { ...epoch, edits: [] }, "bot", 1)).toThrow("career pair");
  const comparison = seasonComparison("demo", epoch, "bot", 1);
  epoch.gains.mastery = 0;
  expect(comparison.pair.gains.mastery).toBe(0.25);
  const live = await openLivePanel({ ...study(1), comparisons: [comparison] });
  try {
    const { id, A, B } = live.enroll("guest", "demo");
    expect([A, B].map(token => live.resolve("guest", id, token)).sort()).toEqual(["previous", "verified"]);
  } finally { live.close(); }
});

test("only authorized host sessions survive restart, with immutable binding and withdrawal", async () => {
  const dir = mkdtempSync(join(tmpdir(), "live-"));
  const player = "private-participant", session = "private-session";
  let consent = false;
  const config = { ...study(2), file: join(dir, "panel.sqlite"), authorize: (auth: string) => auth ? { player: auth, consent } : null };
  let live = await openLivePanel(config);
  try {
    expect(() => live.enroll("", "demo")).toThrow("authorization");
    expect(() => live.enroll(player, "demo")).toThrow("consent");
    consent = true;
    const ballot = live.enroll(player, "demo"), other = live.enroll("other", "demo");
    expect(Object.keys(ballot).sort()).toEqual(["A", "B", "id"]);
    const { id, A, B } = ballot;
    const event = { id, token: A, build: live.resolve(player, id, A), session, started: 1 };
    const end = { ...event, ended: 5, outcome: "completed" as const };
    expect(() => live.finish(player, end)).toThrow("unmatched");
    expect(() => live.start("other", event)).toThrow();
    expect(() => live.start(player, { ...event, build: live.resolve(player, id, B) })).toThrow("binding");
    live.start(player, event);
    live.close();
    expect(readFileSync(config.file, "utf8")).not.toContain(player);
    expect(readFileSync(config.file, "utf8")).not.toContain(session);
    await expect(openPanel(config)).rejects.toThrow("contract");
    await expect(openLivePanel({ ...config, playersPerGame: 3 })).rejects.toThrow("contract");
    live = await openLivePanel(config);
    expect(live.enroll(player, "demo")).toEqual(ballot);
    live.start(player, event);
    expect(() => live.start(player, { ...event, started: 2 })).toThrow("duplicate");
    expect(() => live.start("other", { ...event, id: other.id, token: other.A, build: live.resolve("other", other.id, other.A) })).toThrow("duplicate");
    expect(() => live.finish(player, { ...end, token: B, build: live.resolve(player, id, B) })).toThrow("unmatched");
    live.finish(player, end);
    live.close();
    live = await openLivePanel(config);
    live.finish(player, end);
    expect(() => live.finish(player, { ...end, ended: 6 })).toThrow("duplicate");
    consent = false;
    expect(() => live.finish(player, end)).toThrow("consent");
    expect(live.withdraw(player)).toBe(1);
    consent = true;
    expect(() => live.enroll(player, "demo")).toThrow("withdrawn");
    expect(() => live.finish(player, end)).toThrow();
    expect(live.report(200).comparisons[0]).toMatchObject({ withdrawn: 1, enrolled: 1, denominator: 0 });
  } finally { live.close(); rmSync(dir, { recursive: true, force: true }); }
});

test("paired returns need host coverage; pending, lost and immature windows are not negatives", async () => {
  const live = await openLivePanel(study(3));
  try {
    for (const player of ["missing", "returned", "absent"]) {
      const { id, A, B } = live.enroll(player, "demo");
      const candidate = live.resolve(player, id, A) === "right" ? A : B;
      for (const [i, token] of [A, B].entries()) {
        const event = { id, token, build: live.resolve(player, id, token), session: player + i, started: i * 10 };
        live.start(player, event);
        live.finish(player, { ...event, ended: event.started + 10, outcome: "quit" });
      }
      live.respond(player, { id, choice: "tie", replay: "both" });
      expect(() => live.seal(player, id, 119)).toThrow("incomplete");
      const event = { id, token: candidate, build: "right", session: player + 2, started: 30 };
      if (player !== "absent") live.start(player, event);
      if (player === "missing") {
        expect(() => live.seal(player, id, 120)).toThrow("incomplete");
        expect(live.report(999).comparisons[0]).toMatchObject({ pending: 1, denominator: 0, delta: null });
        live.seal(player, id, "lost");
        expect(() => live.seal(player, id, 120)).toThrow("sealed");
      } else {
        if (player === "returned") live.finish(player, { ...event, ended: 120, outcome: "completed" });
        expect(live.report(999).totals.followed).toBe(player === "absent" ? 1 : 0);
        live.seal(player, id, 120);
      }
    }
    expect(live.report(119).totals.followed).toBe(0);
    const report = live.report(120);
    expect(report.comparisons[0]).toMatchObject({ paired: 3, lost: 1, denominator: 2, candidateOnly: 1, neither: 1,
      delta: 0.5, interval95: null, stopped: true, decision: "insufficient" });
    expect(report.signals).toEqual({});
    expect(report.automaticPublish).toBe(false);
  } finally { live.close(); }
});

test("only a complete host cohort can freeze independently validated signals for the next season", async () => {
  // Exercise both trust branches with in-memory fixtures only.
  for (const source of ["synthetic", "human"] as const) {
    const config = study(2);
    const schedule = { episodes: 4, memory: 2, exploreEvery: 2 };
    const baseline = { ...profile, history: career([0, 1].map(i => ({ moves: [i], ticks: 1, risk: 0, progress: 0,
      win: false, violations: 0 })), schedule, 1, 0) };
    const comparisons = ["demo", "holdout"].map(game => ({ baseline, candidate: profile, pair: { ...config.comparisons[0].pair, game } }));
    const live = await openLivePanel({ ...config, source, comparisons });
    const evolution = { axis: "depth" as const, minimum: 0.1, population: 2, rounds: 1, goals: { mastery: 0 }, career: schedule,
      psychology: { min: { curiosity: 0.1 }, max: { fatigue: 0.9 }, maxQuitProbability: 0.6 } };
    try {
      for (const game of ["demo", "holdout"]) for (const i of [0, 1]) {
        const player = `${game}-${i}`;
        if (game === "holdout") expect(() => live.enroll(`demo-${i}`, game)).toThrow("leakage");
        const { id, A, B } = live.enroll(player, game);
        const candidate = live.resolve(player, id, A) === "right" ? A : B;
        for (const [started, token] of [A, B, candidate].entries()) {
          const event = { id, token, build: live.resolve(player, id, token), session: player + started, started };
          live.start(player, event);
          live.finish(player, { ...event, ended: started + 1, outcome: token === candidate && started < 2 ? "completed" : "quit" });
        }
        if (!i) live.respond(player, { id, choice: candidate === A ? "A" : "B", replay: candidate === A ? "B" : "A" });
        expect(() => live.freezeEvolution(102, evolution)).toThrow("cohort");
        live.seal(player, id, 102);
      }
      const report = live.report(102);
      expect(report.quit).toMatchObject({ reason: source === "human" ? "eligible" : "synthetic",
        validation: { responses: 2, positives: 2, players: 2 } });
      if (source === "synthetic") {
        expect(report.signals).toEqual({});
        expect(() => live.freezeEvolution(102, evolution)).toThrow("human");
        continue;
      }
      expect(() => live.freezeEvolution(102, { ...evolution, psychology: { maxQuitProbability: -1 } })).toThrow("threshold");
      report.signals.psychology!.quit!.intercept = Infinity;
      const next = live.freezeEvolution(102, evolution);
      expect(next).toMatchObject(evolution);
      expect(next.preferences).toEqual(report.preferences.model!);
      expect(next.psychology!.replay!.outcome).toBe("return");
      expect(Number.isFinite(next.psychology!.quit!.intercept)).toBe(true);
      expect(Object.isFrozen(next.psychology!.quit!.weights)).toBe(true);
      evolution.psychology.min.curiosity = 0;
      expect(next.psychology!.min!.curiosity).toBe(0.1);
      live.withdraw("holdout-1");
      expect(live.report(102).signals).toEqual({});
      expect(() => live.freezeEvolution(102, evolution)).toThrow("cohort");
    } finally { live.close(); }
  }
});

test("fixed sample, one independent pair per player, no early winner or automatic publication", async () => {
  const live = await openLivePanel(study(10));
  try {
    for (let i = 0; i < 10; i++) {
      const player = `bot-${i}`;
      const { id, A, B } = live.enroll(player, "demo");
      const candidate = live.resolve(player, id, A) === "right" ? A : B;
      for (const [started, token] of [A, B, candidate, candidate].entries()) {
        const event = { id, token, build: live.resolve(player, id, token), session: player + started, started };
        live.start(player, event);
        live.finish(player, { ...event, ended: started + 1, outcome: "completed" });
      }
      expect(live.report(102).comparisons[0].decision).toBe("collecting");
      live.seal(player, id, 102);
    }
    expect(() => live.enroll("overflow", "demo")).toThrow("full");
    const report = live.report(102);
    expect(report.comparisons[0]).toMatchObject({ denominator: 10, candidateOnly: 10, delta: 1, stopped: true, decision: "candidate" });
    expect(report.comparisons[0].interval95!.lower).toBeCloseTo(1 - Math.sqrt(2 * Math.log(40) / 10));
    expect(report.automaticPublish).toBe(false);
    live.withdraw("bot-1");
    expect(live.report(102).comparisons[0]).toMatchObject({ denominator: 9, stopped: true, decision: "insufficient" });
  } finally { live.close(); }
});
