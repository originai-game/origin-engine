import { expect, test } from "bun:test";
import { Database } from "bun:sqlite";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { decisions, direct, diversity, learnEffects, previewElite, replayJourney, runBranches, runEvolution, type Experiment, type Season, type Trial } from "../src/critic.ts";
import { workspace } from "../src/critic/source.ts";
import { digest, lineage } from "../src/critic/memory.ts";
import { GameplayTrace } from "../src/node/gameplay.ts";

const scene = { maxTicks: 3, gameplay: { goal: { target: "facts.score", atLeast: 2 }, progress: "facts.score" } };
const player = { name: "steady" };
function trial(seed: number): Trial {
  const trace = new GameplayTrace({ ...scene.gameplay, risk: null, maxStallTicks: null });
  trace.sample(0, () => 0);
  trace.sample(3, () => 2);
  return { seed, ok: true, violations: 0, uncovered: 0, numeric: {}, booleans: {}, evidence: { trajectory: "t", hash: "end",
    execution: "snapshot", anchor: { hash: "a", bundleSha256: "b", tick: 9 }, gameplay: trace.report() } };
}

test("intervention evidence uses the common horizon and reports missing support", () => {
  const run: Experiment = ({ seeds, variants }) => variants.map(({ name, sets }) => {
    const t = trial(seeds[0]);
    t.evidence.changes = [{ tick: 1, target: "Tank.fill", before: 4, after: 2, events: ["use"] },
      { tick: 2, target: "facts.score", before: 0, after: 2, events: ["earn"] }];
    if (sets) {
      expect(sets).toEqual([{ target: "Tank.fill", value: 2 }]);
      t.evidence.changes.pop();
      if (t.seed === 7) t.evidence.gameplay.metrics.elapsedTicks = 1;
    }
    return { name, policy: player.name, seeds: [t] };
  });
  const result = learnEffects(run, scene, [5, 7], [player], ["Tank.fill", "Tank.constant"]);
  expect(result.edges).toEqual([{ source: "Tank.fill", target: "facts.score", observed: 1, tested: 2, total: 2, direction: "decrease", consistent: false }]);
  expect(result.observations[0].interventions[0].effects[0].controlEvents).toEqual(["earn"]);
});

test("each requested cue needs a distinct trigger and matching deadline", () => {
  const t = trial(4);
  const direction = { beats: [{ domain: "audio" as const, intent: "hear each gate", trigger: "gate", cue: "bell", withinTicks: 1 }] };
  const check = () => direct(direction, [{ player: player.name, trial: t }]);
  t.evidence.events = [];
  expect(check().passed).toBe(false);
  const event = (tick: number, event: string) => ({ tick, event, entity: null, payload: {} });
  t.evidence.events.push(event(9, "bell"), event(9, "gate"), event(10, "gate"), event(10, "bell"));
  expect(check().coverage[0].runs[0].missed).toBe(1);
  t.evidence.events.push(event(11, "bell"));
  expect(check().passed).toBe(true);
});

test("studio repairs upstream systems first and rejects cues for another transaction", () => {
  const t = trial(4);
  const common = { withinTicks: 1, match: "order", intent: "confirm purchase" };
  const check = () => direct({ beats: [
    { ...common, domain: "audio", trigger: "paid", cue: "bell" },
    { ...common, domain: "economy", trigger: "buy", cue: "paid" },
  ] }, [{ player: player.name, trial: t }]);
  const event = (event: string, order: number) => ({ event, tick: 9, payload: { order }, entity: null });
  t.evidence.events = [event("buy", 1), event("paid", 2), event("bell", 1)];
  expect(check().stages.map(s => s.repair.map(b => b.domain))).toEqual([["economy"], ["audio"]]);
  t.evidence.events = [event("buy", 1), event("buy", 2), event("paid", 2), event("paid", 1), event("bell", 1), event("bell", 2)];
  expect(check().passed).toBe(true);
});

test("diversity preserves different rhythms and reconstructs the best version within each cell", () => {
  const root = mkdtempSync(join(tmpdir(), "elites-")), file = "src/play.ts";
  mkdirSync(join(root, "src"));
  writeFileSync(join(root, file), "0");
  const work = workspace(root);
  try {
    const epochs: Parameters<typeof diversity>[0] = [];
    for (const [i, rhythm] of ["act", "rest", "act"].entries()) {
      const edit = { file, name: "price", offset: 0, before: String(i), after: String(i + 1) };
      work.reset([...epochs.flatMap(e => e.edits), edit]);
      epochs.push({ parent: epochs.at(-1)?.identity ?? work.identity, identity: work.stagedIdentity(), edits: [edit],
        reason: "verified", gains: {}, proposals: 1, winners: [], phenotype: { rhythms: [rhythm], quality: i / 4, openings: 1 } });
    }
    expect(diversity(epochs).map(e => e.epoch)).toEqual([2, 1]);
    expect(previewElite(root, epochs, epochs[1].identity)).toEqual([{ file, source: "2" }]);
    expect(() => previewElite(root, epochs, epochs[0].identity)).toThrow("unknown elite");
    epochs[2].edits[0].after = "4";
    expect(() => previewElite(root, epochs, epochs[2].identity)).toThrow("checkpoint");
  } finally { work.close(); rmSync(root, { recursive: true, force: true }); }
});

test("journeys require both actual load and a new save revision, including on fresh replays", () => {
  const stage = { scene, player, slot: "bag", field: "count", loaded: "facts.loaded", saved: "facts.score" };
  const run = (load: boolean, write: boolean): Experiment => ({ seeds, store }) => {
    const t = trial(seeds[0]);
    const prev = store!.bag?.revision ?? 0;
    t.numeric = { "facts.loaded": load ? prev * 2 : 0, "facts.score": (prev + 1) * 2 };
    t.evidence.store = { bag: { value: { count: t.numeric["facts.score"] }, revision: write || !prev ? prev + 1 : prev } };
    return [{ name: "control", policy: player.name, seeds: [t] }];
  };
  const check = (load: boolean, write: boolean) => replayJourney(run(load, write), [7, 8], { stages: [stage, stage] }, [1, 0]);
  expect(check(true, true).stages.map(r => [r.seed, r.saved])).toEqual([[8, 2], [7, 4]]);
  expect(check(false, true).passed).toBe(false);
  expect(check(true, false).passed).toBe(false);
  expect(check(true, true).passed).toBe(true);
});

test("applied history follows exact ancestors and never reopens an exposed seed", () => {
  const directory = mkdtempSync(join(tmpdir(), "design-history-"));
  try {
    const config = { directory, game: "orchard" };
    const a = "a".repeat(64), b = "b".repeat(64), c = "c".repeat(64);
    const first = lineage(config, a, [1], [2]);
    const concurrent = lineage(config, a, [1], [2]);
    first.reserve();
    expect(() => concurrent.reserve()).toThrow();
    expect(() => lineage(config, a, [2], [3])).toThrow("holdout");
    expect(() => lineage(config, a, [3], [1])).toThrow("exposed");
    const winner = { prediction: { mechanism: "combo" }, code: { passed: true }, critic: { passed: true, gains: { depth: 0.5 } },
      playtests: [{ rhythm: ["act", "rest"] }] } satisfies Parameters<typeof first.record>[1];
    first.record(b, winner);
    const second = lineage(config, b, [1], [4]);
    expect(second.versions[0].rhythms).toEqual(["act,rest"]);
    expect(lineage(config, c, [1], [4]).versions).toEqual([]);
    second.reserve();
    second.record(c, winner);
    expect(lineage(config, c, [1], [5]).versions.map(v => v.parent)).toEqual([b, a]);
  } finally { rmSync(directory, { recursive: true, force: true }); }
});

test("season restart skips spent blocks and refuses changed study or source", async () => {
  const dir = mkdtempSync(join(tmpdir(), "season-"));
  const root = join(dir, "game"), memory = { directory: join(dir, "memory"), game: "orchard" };
  mkdirSync(join(root, "src"), { recursive: true });
  const file = "src/play.ts";
  writeFileSync(join(root, file), "const price = 2;");
  const plan: Season = { season: "winter", patience: 2, holdouts: [[3], [4], [5]], seeds: [1], scene, budget: 2,
    objective: "explore", mode: "invent", personas: [], modules: [{ file }], reviewer: decisions(), generate: async () => ({}),
    isolation: { engine: "", tsrs: "", bun: "" }, evolution: { memory, axis: "depth", minimum: 0.1, population: 2, rounds: 1 } };
  const session = decisions();
  try {
    await expect(runEvolution(root, session, { ...plan, holdouts: [[3], [3]] })).rejects.toThrow("independent");
    // Interrupt the first attempt before play; another process consumes the first two blocks.
    await expect(runEvolution(root, session, plan)).rejects.toThrow("personas");
    lineage(memory, "a".repeat(64), [1], [3, 4]).reserve();
    const paused = await runEvolution(root, session, plan, 1);
    expect(paused.reason).toBe("paused");
    expect(paused.epochs.map(e => e.reason)).toEqual(["spent holdout"]);
    await expect(runEvolution(root, session, { ...plan, patience: 1 })).rejects.toThrow("contract");
    const stopped = await runEvolution(root, session, { ...plan, apply: true });
    expect(stopped.reason).toBe("plateau");
    expect(stopped.applied).toBe(false);
    expect(stopped.epochs.length).toBe(2);
    expect(await runEvolution(root, session, plan)).toEqual(stopped);
    writeFileSync(join(root, file), "const price = 3;");
    await expect(runEvolution(root, session, plan)).rejects.toThrow("project changed");
  } finally { rmSync(dir, { recursive: true, force: true }); }
});

test("branches inherit only their elite prefix and resume with disjoint seed blocks", async () => {
  const dir = mkdtempSync(join(tmpdir(), "branches-")), root = join(dir, "game");
  const memory = { directory: join(dir, "memory"), game: "orchard" };
  const file = "src/play.ts", helper = "src/helper.ts";
  mkdirSync(join(root, "src"), { recursive: true });
  writeFileSync(join(root, file), "0");
  const plan: Season = { season: "spring", patience: 3, holdouts: [[2], [3], [4]], seeds: [1], scene, budget: 2, apply: true,
    objective: "explore", mode: "invent", personas: [], modules: [{ file, region: "0" }, { file: helper, create: true }],
    reviewer: decisions(), generate: async () => ({}), isolation: { engine: "", tsrs: "", bun: "" },
    evolution: { memory, axis: "depth", minimum: 0.1, population: 2, rounds: 1 } };
  const work = workspace(root);
  try {
    // Populate the real journal with two verified checkpoints without a native game build.
    await expect(runEvolution(root, decisions(), plan)).rejects.toThrow("personas");
    const price = { file, name: "price", offset: 0, before: "0", after: "1" };
    const add = { file: helper, name: "helper", offset: 0, before: "", after: "export {};" };
    work.read(helper, true);
    work.reset([price]);
    const a = work.stagedIdentity();
    work.reset([price, add]);
    const b = work.stagedIdentity();
    const path = join(memory.directory, `season-${digest([memory.game, plan.season])}.sqlite`);
    const db = new Database(path);
    try {
      const append = db.query("INSERT INTO journal(body) VALUES (?)");
      for (const [i, edit] of [price, add].entries()) {
        append.run(JSON.stringify({ parent: i ? a : work.identity, identity: i ? b : a, edits: [edit], gains: {}, reason: "verified",
          winners: [[{ key: "Space", tick: i, down: true }]], proposals: 1, phenotype: { rhythms: ["act"], openings: i + 1, quality: 1 } }));
      }
    } finally { db.close(); }
    const left = { elite: a, seeds: [5], holdouts: [[6], [7]], session: decisions(), reviewer: decisions() };
    const right = { elite: b, seeds: [8], holdouts: [[9], [10]], session: decisions(), reviewer: decisions() };
    await expect(runBranches(root, plan, [left, left])).rejects.toThrow("distinct elites");
    await expect(runBranches(root, plan, [{ ...left, elite: work.identity }])).rejects.toThrow("unknown elite");
    await expect(runBranches(root, plan, [left, { ...right, reviewer: left.session }])).rejects.toThrow("sessions");
    lineage(memory, a, [11], [12]).reserve();
    for (const seed of [1, 4, 5, 7, 11, 12]) {
      await expect(runBranches(root, plan, [left, { ...right, seeds: [seed] }])).rejects.toThrow("independent");
    }
    // Both changed regions and creation permissions must be rebased before play.
    for (const branch of [left, right]) await expect(runBranches(root, plan, [branch])).rejects.toThrow("personas");
    lineage(memory, a, [5], [6, 7]).reserve();
    lineage(memory, b, [8], [9, 10]).reserve();
    const paused = await runBranches(root, plan, [left, right], 1);
    expect(paused.map(r => [r.epochs[0].parent, r.reason])).toEqual([[a, "paused"], [b, "paused"]]);
    await expect(runBranches(root, plan, [{ ...left, seeds: [13] }])).rejects.toThrow("contract");
    const finished = await runBranches(root, plan, [right, left]);
    expect(finished.map(r => [r.head, r.epochs.length, r.applied])).toEqual([[b, 2, false], [a, 2, false]]);
    // Only the later fork's contract includes the second winning control.
    const archive = new Database(path);
    try {
      archive.exec("UPDATE journal SET body = json_set(body, '$.winners[0][0].tick', 2) WHERE id = 3");
      expect(await runBranches(root, plan, [left])).toEqual([finished[1]]);
      await expect(runBranches(root, plan, [right])).rejects.toThrow("contract");
      archive.query("UPDATE journal SET body = json_set(body, '$.parent', ?) WHERE id = 3").run(work.identity);
      await expect(runBranches(root, plan, [right])).rejects.toThrow("ancestry");
    } finally { archive.close(); }
    expect(plan.modules).toEqual([{ file, region: "0" }, { file: helper, create: true }]);
    work.reset([]);
    expect(work.stagedIdentity()).toBe(work.identity);
  } finally { work.close(); rmSync(dir, { recursive: true, force: true }); }
});
