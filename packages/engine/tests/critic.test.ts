import { expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { adaptivePlay, critique, decisions, diagnose, improve, play, propose, runCritic, search, traceInfluence, type Experiment, type Study, type Trial } from "../src/critic.ts";
import { discover } from "../src/critic/influence.ts";
import { draft, equivalent, modules, type DesignBrief } from "../src/critic/designer.ts";
import { designerMemory, repairMemory } from "../src/critic/memory.ts";
import { generation, leaders, prediction, validateGoals, type Competitor } from "../src/critic/evolution.ts";
import { career } from "../src/critic/career.ts";
import { assignPreference, fitPreferences } from "../src/critic/preferences.ts";
import { reviewCode } from "../src/critic/review.ts";
import { locate, proposals, workspace } from "../src/critic/source.ts";

const choice = { type: "choice", instructions: "move", criteria: { idle: "wait", go: "go" } } as const;
const batch = { first: choice, second: choice };

test("a batch is cached as a unit; replay refuses unseen observations without consulting a provider", async () => {
  let calls = 0;
  const provider = async () => {
    calls++;
    return { first: { choice: "go", confidence: 0 }, second: { choice: "idle" } };
  };
  const session = decisions({ provider });
  const [a, b] = await Promise.all([session.ask(0, batch), session.ask(0, batch)]);
  expect(a).toEqual(b);
  expect(a.answers.first.confidence).toBe(0);
  const replay = decisions({ provider, replay: JSON.parse(JSON.stringify(session.records)) });
  expect(await replay.ask(0, batch)).toEqual(a);
  await expect(replay.ask(1, batch)).rejects.toThrow("replay mismatch");
  expect(calls).toBe(1);
});

test("a partial batch, illegal action or slow provider falls back to the first legal choice", async () => {
  for (const second of ["go", "constructor"]) {
    const invalid = decisions({ provider: async () => ({ first: { choice: "go" }, second: { choice: second, confidence: second === "go" ? 2 : 1 } }) });
    expect((await invalid.ask({}, batch)).source).toBe("invalid");
  }
  const partial = decisions({ provider: async () => ({ first: { choice: "go" } }) });
  expect((await partial.ask({}, batch)).answers.first.choice).toBe("idle");
  const slow = decisions({ provider: () => new Promise(() => {}), timeoutMs: 5 });
  expect((await slow.ask({}, batch)).source).toBe("timeout");
});

test("equal budgets reveal only previously purchased outcomes, without sampling twice", async () => {
  const labels = ["one", "two", "three", "four", "five"];
  const seen: number[] = [];
  const session = decisions({ provider: async ({ input, questions }) => {
    seen.push(JSON.parse(input).trials.length);
    return { next: { choice: Object.keys(questions.next.criteria).at(-1)! } };
  } });
  for (const mode of ["adaptive", "grid", "random", "binary"] as const) {
    const report = await search(session, mode, "find minimum passing", labels, 4, i => ({ passed: i >= 3, evidence: i }));
    expect(new Set(report.trials.map(t => t.index)).size).toBe(4);
    if (mode === "binary") expect(report.trials.slice(0, 2).map(t => t.index)).toEqual([2, 3]);
    if (mode === "adaptive") expect(report.firstPass).toBe(1);
  }
  expect(seen).toEqual([0, 1, 2, 3]);
});

const scene = { maxTicks: 6, gameplay: { goal: { target: "facts.score", atLeast: 6 }, progress: "facts.score" } };

test("trace cyclic writers but only tune reachable literals inside the approved files", () => {
  const file = "src/play.ts";
  const data = { file, line: 1, kind: "const", reads: [] as string[], literals: [{ name: "pace", offset: 0, text: "8" }] };
  const routes = traceInfluence([
    { ...data, name: "facts", kind: "facts", writes: ["facts.score"], reads: ["total"] },
    { ...data, name: "Play", kind: "system", writes: ["total"], reads: ["total", "pace"], literals: [{ name: "boundary", offset: 1, text: "<" }] },
    { ...data, name: "pace", writes: ["pace"] },
    { ...data, name: "pace", file: "src/other.ts", writes: ["pace"] },
    { ...data, name: "unrelated", writes: ["other"] },
  ], scene.gameplay, ["goal"]);
  expect(routes.map(r => r.name)).toEqual(["facts", "Play", "pace", "pace"]);
  expect(routes[2].path).toEqual(["facts.score", "total", "pace"]);
  const sites = discover(routes, { files: [file] }, () => "8<");
  expect(proposals(sites)([]).map(([edit]) => edit.after)).toEqual(["6", "7", "9", "10"]);
  expect(() => discover(routes, {}, () => "9<")).toThrow("mismatch");
});

test("independent review vetoes shortcuts, uncertainty and unavailable reviewers", async () => {
  const edits = [{ file: "src/a.ts", name: "cap", offset: 0, before: "8", after: "9" }];
  for (const verdict of ["bypass", "regression", "unknown", "approve", "invalid"]) {
    const reviewer = decisions({ provider: async () => ({ code: { choice: verdict } }) });
    expect((await reviewCode(reviewer, "score", edits, () => "8", [])).passed).toBe(verdict === "approve");
  }
  expect((await reviewCode(decisions(), "score", edits, () => "8", [])).passed).toBe(false);
});

test("repair memory transfers direction across games without copying the other game's literal", () => {
  const dir = mkdtempSync(join(tmpdir(), "og-memory-"));
  try {
    const edit = { file: "src/game.ts", name: "pace", offset: 0, before: "3", after: "4" };
    repairMemory(dir, "facts.score", ["stall", "goal"]).remember("first", [edit]);
    const memory = repairMemory(dir, "facts.score", ["goal", "stall"]);
    expect(memory.support([{ ...edit, file: "src/other.ts", before: "42", after: "45" }])).toBe(1);
    expect(memory.support([{ ...edit, after: "2" }])).toBe(0);
    expect(repairMemory(dir, "facts.score", ["risk"]).support([edit])).toBe(0);
  } finally { rmSync(dir, { recursive: true }); }
});

test("a generated extraction replaces only the authorized region and creates its helper only on apply", async () => {
  const root = mkdtempSync(join(tmpdir(), "og-design-"));
  const file = "src/play.ts", helper = "src/reward.ts";
  mkdirSync(join(root, "src"));
  writeFileSync(join(root, file), "export const gain = 1;\nexport const cap = 5;");
  const work = workspace(root);
  try {
    expect(() => modules([{ file, create: true }], work.read)).toThrow("new module");
    expect(() => modules([{ file, region: "export" }], work.read)).toThrow("unique");
    const brief: DesignBrief = { ...scene, mode: "refactor", objective: "extract reward", focus: "refactor",
      modules: modules([{ file, region: "export const gain = 1;" }, { file: helper, create: true }], work.read),
      dependencies: [], observations: [], previous: [] };
    const first = { file, source: 'export { gain } from "./reward";' };
    const propose = (changes: typeof first[]) => draft(async () => ({ hypothesis: "extract", changes }), brief);
    await expect(propose([first, first])).rejects.toThrow("unauthorized");
    await expect(propose([{ ...first, file: "src/other.ts" }])).rejects.toThrow("unauthorized");
    const { edits } = await propose([first, { file: helper, source: "export const gain = 1;" }]);
    work.reset(edits);
    work.finish(edits, false);
    expect(() => readFileSync(join(root, helper))).toThrow();
    work.finish(edits, true);
    expect(readFileSync(join(root, file), "utf8")).toBe(first.source + "\nexport const cap = 5;");
    expect(readFileSync(join(root, helper), "utf8")).toBe("export const gain = 1;");
  } finally { work.close(); rmSync(root, { recursive: true }); }
});

test("equal final states cannot hide divergent intermediate play in a refactor", () => {
  const a = trial(7, 6, false), b = trial(7, 6, false);
  expect(equivalent(a, b)).toBe(false);
  a.evidence.trajectory = b.evidence.trajectory = "same";
  b.evidence.anchor.bundleSha256 = "other build";
  expect(equivalent(a, b)).toBe(true);
  b.evidence.trajectory = "different";
  expect(equivalent(a, b)).toBe(false);
});

test("an intervening edit prevents the entire cross-file writeback", () => {
  const root = mkdtempSync(join(tmpdir(), "og-source-"));
  mkdirSync(join(root, "src"));
  const sites = ["src/a.ts", "src/b.ts"].map(file => ({ file, name: "pace", prefix: "pace = ", min: 1, max: 2, integer: true }));
  for (const { file } of sites) writeFileSync(join(root, file), "const pace = 1;");
  const work = workspace(root);
  try {
    const expand = proposals(locate(work.read, sites));
    const both = expand(expand([])[0])[0];
    expect(both).toHaveLength(2);
    work.reset(both);
    work.finish(both, false);
    writeFileSync(join(root, "src/b.ts"), "external");
    expect(() => work.finish(both, true)).toThrow("project changed");
    expect(readFileSync(join(root, "src/a.ts"), "utf8")).toBe("const pace = 1;");
    expect(readFileSync(join(root, "src/b.ts"), "utf8")).toBe("external");
  } finally { work.close(); rmSync(root, { recursive: true }); }
});

function trial(seed: number, tick: number, reached: boolean): Trial {
  return { seed, ok: true, violations: 0, uncovered: 0, numeric: { "facts.score": tick, "facts.secret": 99 }, booleans: {},
    evidence: { anchor: { tick: 0, hash: "start", bundleSha256: "bundle" }, hash: `end${tick}`, execution: "snapshot",
      gameplay: { outcome: reached ? "met" : "missed", missed: reached ? [] : ["goal"], unclear: [], stallStart: 0,
        episodes: [], milestones: [], metrics: { reached, elapsedTicks: tick, progress: tick, longestStallTicks: 0 } } } };
}
const simulate: Experiment = plan => plan.policies.flatMap(policy => plan.variants.map(({ name }) => ({
  name, policy: policy.name, seeds: plan.seeds.map(seed => trial(seed, plan.maxTicks, name === "boost")),
})));

function timedPlay(seed: number, release: boolean, multiplier = 1) {
  const run: Experiment = plan => plan.policies.map(({ name, inputs }) => {
    const presses = inputs!.filter(i => i.down).map(i => i.tick);
    const timed = release && presses[0] === 1 && !presses.includes(4);
    const t = trial(seed, timed ? 5 : 6, timed || presses.length === 2);
    t.evidence.trajectory = JSON.stringify(presses);
    t.evidence.gameplay.metrics.progress = multiplier * presses.length;
    t.evidence.gameplay.metrics.riskTicks = timed ? 2 : 0;
    return { policy: name, name: "control", seeds: [t] };
  });
  return adaptivePlay(run, scene, seed, { name: "picker", intent: "score", memory: 1, visible: [], reactionTicks: 1,
    everyTicks: 3, actions: [{ label: "hold", key: "Space", duration: 2 }, { label: "wait", duration: 1 }] }, 2);
}

test("adaptive play finds a faster risky release; a flat score multiplier buys no mastery", () => {
  const base = timedPlay(7, false), mixed = timedPlay(7, true);
  expect(mixed.winner.moves).toEqual([0, 1]);
  expect(mixed.winner.round).toBe(1);
  expect(mixed.attempts).toHaveLength(4);
  expect(mixed.metrics).toEqual({ depth: 1, mastery: 1 / 6, variety: 1, tradeoffs: 1 });
  expect(critique([base], [timedPlay(7, false, 100)], "mastery", 0.1).passed).toBe(false);
  expect(critique([base], [mixed], "mastery", 1 / 6).passed).toBe(true);
  expect(critique([base, timedPlay(91, false)], [mixed, timedPlay(91, false)], "mastery", 0.05).passed).toBe(false);
  expect(() => critique([base], [timedPlay(91, true)], "depth", 1)).toThrow("unpaired");
  mixed.attempts[1].violations++;
  expect(critique([base], [mixed], "tradeoffs", 1).passed).toBe(false);
});

test("repeated play does not know the best strategy before trying it and can forget it", () => {
  const runs = [6, 3, 5].map((ticks, i) => ({ moves: [i, 1], win: true, ticks, risk: 0, progress: 1, violations: 0 }));
  const schedule = { episodes: 6, memory: 2, exploreEvery: 2 };
  const learned = career(runs, schedule, 3, 0);
  expect(learned.episodes.map(t => t.choice)).toEqual([0, 0, 1, 1, 2, 1]);
  expect(learned.episodes[2].played).toEqual([1]);
  expect(learned.regressions).toBe(0);
  expect(learned.lateNovelty).toBe(1 / 3);
  const forgot = career(runs, { ...schedule, memory: 1 }, 3, 0);
  expect(forgot.episodes.at(-1)?.choice).toBe(2);
  expect(forgot.regressions).toBe(1);
  expect(forgot.boredom).toBe("unmeasured");
});

test("multi-objective floors veto gains and Pareto selection preserves competing strengths", () => {
  const e = { axis: "mastery" as const, minimum: 0.1, population: 2, rounds: 2 };
  expect(() => validateGoals({ ...e, goals: { earlyWins: 0 } }, false)).toThrow("career");
  expect(() => validateGoals({ ...e, goals: { tradeoffs: 0 } }, false)).toThrow("exposure");
  const before = timedPlay(7, false);
  const candidate = (depth: number, mastery: number): Competitor => {
    const after = timedPlay(7, true);
    before.metrics.depth = 0.25;
    after.metrics.depth = depth;
    after.metrics.mastery = mastery;
    return { edits: [], code: { passed: true }, critic: critique([before], [after], "mastery", 0.1, { depth: 0 }) };
  };
  const trials = [candidate(0.5, 0.4), candidate(1, 0.2), candidate(0.5, 0.2), candidate(0, 0.8), candidate(0.75, 0.3)];
  expect(trials[3].critic?.passed).toBe(false);
  expect(leaders(trials).map(a => a.index)).toEqual([0, 4, 1]);
  const ballot = (game: string) => {
    const pair = { game, player: `synthetic-${game}`, baseline: "old", candidate: "new", gains: { depth: 0.5 } };
    const { builds, ballot } = assignPreference(pair, "synthetic");
    const choice = builds.A === "new" ? "A" as const : "B" as const;
    return { pair, response: { id: ballot.id, player: pair.player, choice, replay: "neither" as const } };
  };
  const model = fitPreferences([ballot("training")], [ballot("validation")], "synthetic");
  expect(leaders(trials, model).map(a => a.index)).toEqual([1, 4, 0]);
});

test("invention commits to the proposed mechanism and effect before seeing code results", async () => {
  const e = { axis: "mastery" as const, minimum: 0.1, population: 2, rounds: 2 };
  const brief: DesignBrief = { ...scene, mode: "invent", objective: "reward skill", focus: "invent", modules: [{ file: "src/a.ts", source: "old" }],
    dependencies: [], observations: [], previous: [], evolution: { ...generation(e, []), lessons: [], baseline: [], players: [] } };
  const idea = { hypothesis: "timing matters", prediction: { mechanism: "timing", trigger: "release", strategy: "tap", gain: 0.3 } } as const;
  const proposal = await draft(async b => {
    if (b.phase === "concept") return idea;
    expect(b.concept).toEqual(idea);
    return { hypothesis: "easier target", prediction: { ...idea.prediction, gain: 0.1 }, changes: [{ file: "src/a.ts", source: "new" }] };
  }, brief);
  expect(proposal.prediction?.gain).toBe(0.3);
  expect(proposal.hypothesis).toBe(idea.hypothesis);
});

test("a generation inherits only reviewed parents and transfers outcomes without sharing game text", () => {
  const directory = mkdtempSync(join(tmpdir(), "og-designer-"));
  try {
    const e = { axis: "mastery" as const, minimum: 0.1, population: 2, rounds: 2 };
    const p = { mechanism: "timing", trigger: "release", strategy: "tap", gain: 0.1 };
    expect(() => prediction({ ...p, gain: 0.01 }, e.minimum)).toThrow("prediction");
    const good: Competitor = { edits: [], prediction: prediction(p, e.minimum), code: { passed: true },
      critic: critique([timedPlay(7, false)], [timedPlay(7, true)], e.axis, p.gain) };
    const bad = { ...good, prediction: prediction({ ...p, mechanism: "combo" }, e.minimum),
      critic: critique([timedPlay(7, false)], [timedPlay(7, false)], e.axis, p.gain) };
    const better = { ...good, playtests: [timedPlay(7, true)], critic: { ...good.critic!, gain: 0.5, gains: { mastery: 0.5 } } };
    const trials = [bad, good, better];
    expect(generation(e, trials).parents.map(t => t.index)).toEqual([1]);
    expect(leaders([...trials, { ...better, code: { passed: false } }]).map(t => t.index)).toEqual([2]);
    const memory = (game: string) => designerMemory({ directory, game }, e.axis);
    memory("A").remember(trials, better);
    memory("A").remember(trials, better);
    expect(memory("A").lessons).toEqual([]);
    expect(memory("A").motifs).toEqual([]);
    const motifs = memory("B").motifs;
    expect(motifs).toEqual([{ mechanism: "timing", rhythm: ["act", "rest"] }]);
    expect(generation(e, [], motifs).transfer).toEqual(motifs[0]);
    expect(generation(e, [good], [...motifs, ...motifs]).transfer).toBeUndefined();
    expect(memory("B").lessons).toEqual([{ mechanism: "timing", verified: 1, refuted: 0 }, { mechanism: "combo", verified: 0, refuted: 1 }]);
    expect(designerMemory({ directory, game: "B" }, "depth").lessons).toEqual([]);
  } finally { rmSync(directory, { recursive: true }); }
});

test("a measured failure generates bounded changes; visual regressions or unknowns veto otherwise successful fixes", async () => {
  const knob = { table: "pace", row: "start", field: "speed", min: 2, max: 5, integer: true };
  expect(propose([knob], [4]).map(c => c.tablePatches![0].values.speed)).toEqual([2, 3, 5]);
  expect(() => propose([knob], [9])).toThrow("range");
  const run: Experiment = plan => simulate(plan).map(row => ({ ...row, seeds: row.seeds.map(r => {
    const candidate = row.name !== "control";
    const t = trial(r.seed, plan.maxTicks, candidate);
    t.evidence.tuning = [4];
    t.evidence.frames = [{ tick: plan.maxTicks, hash: t.evidence.hash, tier: "vulkan", png: `iVBORw0KGgo${row.name}` }];
    return t;
  }) }));
  for (const verdict of ["pass", "improved", "fail", "unknown"]) {
    const session = decisions({ provider: async ({ questions }) => Object.fromEntries(Object.keys(questions).map(k =>
      [k, { choice: k === "visual" && !questions.cue ? verdict : Object.keys(questions[k].criteria)[0] }])) });
    const report = await runCritic(run, session, {
      scene, seeds: [7], holdout: [91], objective: "reach 6", visualCriterion: "score visible", knobs: [knob], budget: 1,
      personas: [{ name: "new", intent: "score", visible: [], memory: 1, everyTicks: 3, reactionTicks: 1,
        actions: [{ label: "idle", duration: 1 }, { label: "jump", duration: 1, key: "Space" }] }],
    });
    expect(report.attempts[0].diagnosis.issues).toContain("goal");
    expect(report.result.accepted !== null).toBe(verdict === "pass" || verdict === "improved");
    const moves = report.decisions.filter(d => d.batch.questions.move);
    expect(moves[0].batch.images).toBeUndefined();
    expect(moves[1].batch.images).toHaveLength(1);
    expect(report.decisions.find(d => d.batch.questions.visual && !d.batch.questions.cue)?.batch.images).toHaveLength(2);
  }
  const bad = trial(7, 6, true);
  bad.evidence.frames = [{ tick: 6, tier: "vulkan", hash: "different", png: "iVBORw0KGgo" }];
  await expect(diagnose(decisions(), "score", bad)).rejects.toThrow("unmatched");
});

test("the player sees bounded history and visible facts, then acts after the reaction delay", async () => {
  const session = decisions({ provider: async () => ({ move: { choice: "a1" } }) });
  const episodes = await play(simulate, session, scene, 7, { name: "new", intent: "score", memory: 1, visible: ["facts.score"],
    everyTicks: 3, reactionTicks: 1, actions: [{ label: "idle", duration: 1 }, { label: "jump", duration: 1, key: "Space" }] }, 2);
  expect(episodes[0].policy.inputs.map(i => i.tick)).toEqual([1, 2, 4, 5]);
  expect(JSON.stringify(session.records)).not.toContain("secret");
  expect(JSON.parse(session.records[2].batch.input).history).toEqual([{ attempt: 1, tick: 6, facts: { "facts.score": 6 } }]);
  const result = await diagnose(decisions(), "score", episodes[0].trial);
  expect(result.hypotheses.cue).toBeUndefined();
  expect(result.humanEnjoyment).toBe("unmeasured");
});

test("an apparent improvement cannot survive a holdout regression or changed replay", async () => {
  const study: Study = { scene, players: [{ name: "slow" }, { name: "fast" }], seeds: [1, 2], holdout: [3],
    objective: "score", candidates: [{ name: "boost", sets: [{ target: "Game.rate", value: 2 }] }], budget: 1,
    accept: (a, b) => !a.evidence.gameplay.metrics.reached && b.evidence.gameplay.metrics.reached };
  for (const mode of ["verified", "holdout failed", "replay mismatch"]) {
    const result = await improve(plan => {
      const rows = simulate(plan);
      if (plan.seeds.includes(3)) {
        if (mode === "holdout failed") rows[3].seeds[2].violations++;
        if (mode === "replay mismatch") rows[1].seeds[1].evidence.hash = "changed";
      }
      return rows;
    }, decisions(), study);
    expect(result.reason).toBe(mode);
    expect(result.accepted).toEqual(mode === "verified" ? study.candidates[0] : null);
  }
});
