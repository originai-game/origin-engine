// One native process per seed. Only observations and input transitions cross
// the policy boundary; no policy code runs inside a game system.
import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { bundleHash } from "./bundle-hash.ts";
import { og } from "../index.ts";
import { pathToFileURL } from "node:url";
import { beginBundle, createEngine, fixedClock, type GameToken } from "../runtime.ts";
import { emptyDocument, localPlatform, memoryPersistence } from "../platform-local.ts";
import { PLAYTEST_CLOCK } from "../playtest.ts";
import { attachRenderer, loadNativeHost, native } from "./index.ts";
import { readProject } from "./project.ts";
import { GameplayTrace, type Gameplay } from "./gameplay.ts";
import type { Field, Frame, KeyStep, Policy, Scenario, Trial, Variant } from "../critic/experiment.ts";

const plan: Pick<Scenario, "store" | "track" | "captureTicks" | "captureSize"> & {
  visual: boolean; tuning: Field[];
  gameplay: Gameplay | null;
  prefix: string; commands: string; variants: Variant[]; policies: Policy[]; reads: string[];
  maxTicks: number | null; waitUntil: { event?: string; expect?: string; entity?: string; fieldEq?: Record<string, unknown> } | null;
  anchor: null | { tick: number } | { event: string; occurrence: number | null; limit: number };
} = JSON.parse(readFileSync(0, "utf8"));
const entry = process.argv[2]!;
const seed = Number(process.argv[3]);
const root = process.cwd();
const bundleSha256 = bundleHash(entry);
loadNativeHost();
beginBundle();
const game = (await import(pathToFileURL(entry).href)).default as GameToken;
const project = readProject(root)?.startup;
const visualRun = !!(plan.captureSize || plan.captureTicks || plan.visual);
const created = createEngine(game, { root, seed, deferStart: visualRun, ...(project === undefined ? {} : { project }) });
if (!created.ok) throw new Error(created.reason);
const engine = created.value;
const landmarks = new Set<number>(JSON.parse(process.argv[5] ?? "[]"));
const frames: Frame[] = [];
const [width, height] = plan.captureSize ?? [960, 540];
let tier = "none";
if (landmarks.size) {
  native().og_node_frame_kind(engine.id, "scripted");
  native().og_node_capture_only(engine.id, true);
  const renderer = attachRenderer(engine.id, width, height);
  if (!renderer.ok) throw new Error(renderer.reason);
  tier = renderer.value;
  if (tier === "none" || tier === "vulkan-cpu") throw new Error("visual experiment requires a hardware renderer");
}
const platform = localPlatform(memoryPersistence(plan.store ? { ...emptyDocument(), store: plan.store } : null));
engine.attachPlatform(platform);
engine.setClock(fixedClock(engine, PLAYTEST_CLOCK));
if (visualRun) {
  // Screen projections are observable even in the simulation-only control.
  // Give both runs the same surface before GameDesc.start and the anchor.
  og.ui.previewViewport(engine.world, { ...og.ui.viewport(engine.world), width, height });
  const started = engine.advance(0);
  if (!started.ok) throw new Error(started.reason);
}
const tick = () => engine.probe.tick() as number;

function call(method: string, params: unknown = {}) {
  const { result, error } = JSON.parse(engine.call(JSON.stringify({ jsonrpc: "2.0", id: 1, method, params })));
  if (error || result == null || result === false || result.ok === false) {
    throw new Error(`${method}: ${error?.message ?? result?.reason ?? "refused"}`);
  }
  return result;
}

function schedule(script: string) {
  if (!script.trim()) return;
  const report = call("commands", { script });
  if (report.warnings.length) throw new Error(report.warnings.join("; "));
}

function advance() {
  const before = tick();
  const result = engine.advance(1);
  engine.takeOutputs();
  const warnings = engine.takeLog().filter(l => l.warning);
  if (!result.ok) throw new Error(result.reason);
  if (warnings.length) throw new Error(warnings.map(l => l.text).join("; "));
  if (tick() !== before + 1) throw new Error(`fixed step stalled at tick ${before}`);
}

function reachAnchor() {
  schedule(plan.prefix);
  const a = plan.anchor ?? { tick: 0 };
  if ("tick" in a) {
    while (tick() < a.tick) advance();
    return true;
  }
  let left = a.occurrence ?? 1;
  for (;;) {
    const trace = call("trace_events", { types: [a.event], clear: true, limit: 4096 });
    if (trace.dropped) throw new Error("event trace overflow before anchor");
    left -= trace.events.length;
    if (left <= 0) return true;
    if (tick() >= a.limit) return false;
    advance();
  }
}

// Counter-based noise: changing a decision or the order of branches never
// consumes a random draw from another sample or from the simulation.
function noise(t: number) {
  let x = seed ^ Math.imul(t + 1, 0x9e3779b9);
  x = Math.imul(x ^ (x >>> 16), 0x7feb352d);
  x = Math.imul(x ^ (x >>> 15), 0x846ca68b);
  return ((x ^ (x >>> 16)) >>> 0) / 4294967296;
}

function observationsAtTick() {
  let state: Record<string, unknown> | undefined;
  return (target: string): number => {
    const value = target.startsWith("facts.")
      ? target.split(".").reduce<unknown>((v, k) => (v as Record<string, unknown>)?.[k], state ??= call("state"))
      : call("get", { target }).value;
    if (!Number.isFinite(value)) throw new Error(`expected numeric observation at ${target}`);
    return value;
  };
}

function simulate(policy: Policy, variant: Variant, hashes: string[], replay: boolean) {
  const inputs: KeyStep[] = [];
  const observations: { tick: number; value: number; due: number; missed: boolean }[] = [];
  const interventions: unknown[] = [];
  const events: NonNullable<Trial["evidence"]["events"]> = [];
  const held = new Map<string, boolean>();
  const pending = new Map<number, boolean>();
  const feedback = policy.feedback;
  const traceGame = plan.gameplay && new GameplayTrace(plan.gameplay);
  const limit = plan.maxTicks ?? 60;
  const changes: Trial["evidence"]["changes"] = plan.track && [];
  const previous = new Map<string, number>();
  const evidence = { inputs, observations, interventions, events, changes };
  try {
    call("trace_events", { clear: true });
    const tuning = plan.tuning.map(({ table, row, field }) => {
      const value = call("table_get", { table, row, fields: [field] }).row.values[field];
      if (!Number.isFinite(value)) throw new Error(`expected numeric tuning field ${table}/${row}.${field}`);
      return value as number;
    });
    for (const patch of variant.tablePatches) interventions.push(call("table_patch", patch).values);
    for (const set of [...policy.instrument, ...variant.sets]) {
      call("set", set);
      interventions.push(call("get", { target: set.target }).value);
    }
    schedule(variant.commands ?? plan.commands);
    for (let t = 0; ; t++) {
      const hash = engine.hash();
      if (replay && hashes[t] !== hash) {
        return { ...evidence, status: "diverged", tick: tick(), expected: hashes[t], hash, error: `first replay divergence at tick ${tick()}` };
      }
      if (!replay) hashes.push(hash);
      if (landmarks.has(t)) {
        const shot = engine.probe.capture(width, height);
        if (!shot?.png || shot.tick !== tick() || shot.width !== width || shot.height !== height) {
          throw new Error(`expected ${width}x${height} at world tick ${tick()}, got ${shot?.width}x${shot?.height} at ${shot?.tick}`);
        }
        if (engine.hash() !== hash) throw new Error(`capture changed simulation at world tick ${tick()}`);
        frames.push({ tick: t, hash, tier, png: shot.png });
      }
      // The ring stamps a completed step with its starting tick, not the
      // current world tick used by a zero-step wait_until.
      const trace = call("trace_events", { clear: true, limit: 4096 });
      if (trace.dropped) throw new Error("event trace overflow");
      const start = events.length;
      events.push(...trace.events);
      const condition = plan.waitUntil;
      const observe = observationsAtTick();
      if (plan.track && changes) {
        const names = events.slice(start).map(e => e.event);
        for (const target of plan.track) {
          const before = previous.get(target);
          const after = observe(target);
          if (before !== undefined && before !== after) changes.push({ tick: t, target, before, after, events: names });
          previous.set(target, after);
        }
      }
      const reached = traceGame?.sample(t, observe);
      const stop = condition?.event ? events.slice(start).find(e => e.event === condition.event &&
        (!condition.entity || e.entity === condition.entity) && Object.entries(condition.fieldEq ?? {}).every(([k, v]) => e.payload[k] === v))
        : condition && call("wait_until", { condition, maxTicks: 0 }).evidence;
      if (reached || stop || t === limit) {
        if (condition && !stop) return { ...evidence, status: "censored", tick: tick(), error: "waitUntil not reached" };
        if (variant.decision && variant.decision.tick >= t) throw new Error("decision not reached");
        if (plan.captureTicks?.some(at => at > t)) throw new Error("captureTicks not reached");
        const { timings, ...metrics } = call("state");
        for (const target of plan.reads) metrics[target] = call("get", { target }).value;
        const gameplay = traceGame?.report();
        if (gameplay) metrics.gameplay = gameplay.metrics;
        // Default invariant profiling includes wall-clock durations.
        const { defaults, ...checks } = call("assertions");
        const store = plan.store && platform.document().store;
        return { ...evidence, gameplay, tuning, store, status: "complete", tick: tick(), hash, metrics, stop,
          violations: checks.violations.length, uncovered: checks.uncovered.length, checks };
      }
      const keys = new Map<string, boolean>();
      for (const step of policy.inputs) if (step.tick === t) keys.set(step.key, step.down);
      if (feedback) {
        if (t % (feedback.everyTicks ?? 1) === 0) {
          const value = observe(feedback.target);
          const due = t + feedback.delayTicks;
          const missed = noise(t) < feedback.missRate;
          observations.push({ tick: t, value, due, missed });
          if (!missed) pending.set(due, value < feedback.below);
        }
        if (pending.has(t)) keys.set(feedback.key, pending.get(t)!);
        pending.delete(t);
      }
      if (variant.decision?.tick === t) keys.set(variant.decision.key, variant.decision.down);
      for (const [key, down] of keys) {
        if (held.get(key) === down) continue;
        call("input", { event: { kind: "key", key, action: down ? "down" : "up" } });
        inputs.push({ tick: t, key, down });
        held.set(key, down);
      }
      advance();
    }
  } catch (e) {
    return { ...evidence, status: "invalid", tick: tick(), error: String(e) };
  }
}

function fresh(i: number, ticks: number[] = []) {
  const child = spawnSync(process.execPath, [...process.argv.slice(1), String(i), JSON.stringify(ticks)], {
    encoding: "utf8", input: JSON.stringify(plan), maxBuffer: 64 << 20,
  });
  if (child.status !== 0) throw child.error ?? new Error(child.stderr);
  return JSON.parse(child.stdout) as { anchor: unknown; result: ReturnType<typeof simulate>; hashes: string[]; frames: Frame[] };
}

function firstMismatch(a: unknown, b: unknown, path: string): string | undefined {
  if (a === b) return;
  if (!a || !b || typeof a !== "object" || typeof b !== "object" || Array.isArray(a) !== Array.isArray(b)) return path;
  for (const key of new Set([...Object.keys(a), ...Object.keys(b)])) {
    const mismatch = firstMismatch(Reflect.get(a, key), Reflect.get(b, key), `${path}.${key}`);
    if (mismatch) return mismatch;
  }
}

function experiment() {
  const cases = plan.policies.flatMap(policy => plan.variants.map(variant => ({ policy, variant, hashes: [] as string[] })));
  if (!reachAnchor()) return cases.map(() => ({ status: "unreached", tick: tick(), error: "anchor event not reached" }));
  const storeSha256 = () => plan.store && createHash("sha256").update(JSON.stringify(platform.document().store)).digest("hex");
  const anchor = { tick: tick(), hash: engine.hash(), bundleSha256, storeSha256: storeSha256() };
  if (process.argv[4] !== undefined) {
    const { policy, variant, hashes } = cases[Number(process.argv[4])]!;
    return { anchor, result: simulate(policy, variant, hashes, false), hashes, frames };
  }
  const snapshot = call("snapshot");
  const checkpoint = platform.checkpoint();
  function run(i: number, replay: boolean) {
    call("restore", { id: snapshot.id });
    platform.restore(checkpoint);
    if (tick() !== anchor.tick || engine.hash() !== anchor.hash || storeSha256() !== anchor.storeSha256) throw new Error("anchor restore mismatch");
    const { policy, variant, hashes } = cases[i]!;
    return { anchor, ...simulate(policy, variant, hashes, replay) };
  }
  const rows = cases.map((_, i) => run(i, false));
  for (let i = rows.length - 1; i >= 0; i--) {
    const repeat = run(i, true);
    if (repeat.status === "diverged") rows[i] = repeat;
    else if (JSON.stringify(rows[i]) !== JSON.stringify(repeat)) {
      rows[i] = { ...repeat, status: "diverged", error: "replay evidence differs" };
    }
  }
  // A stream request in flight can outlive its snapshot. Discard the whole
  // block, never pair a fresh replay with a fork. Keep the failed A/A as
  // evidence even when two independent runs from startup agree.
  const failed = rows.findIndex(r => r.status === "diverged");
  const failure = failed < 0 ? undefined : { ...rows[failed], policy: cases[failed]!.policy.name, variant: cases[failed]!.variant.name };
  if (failure) {
    for (const [i, c] of cases.entries()) {
      const a = fresh(i);
      const b = fresh(i);
      if (JSON.stringify(a.anchor) !== JSON.stringify(anchor) || JSON.stringify(a) !== JSON.stringify(b)) {
        return cases.map(() => ({ anchor, status: "diverged", tick: anchor.tick, error: "fresh replay or anchor differs", forkFailure: failure }));
      }
      c.hashes = a.hashes;
      rows[i] = { anchor, ...a.result };
    }
  }
  return rows.map((result, i) => {
    let captures: Frame[] | undefined;
    if ((plan.visual || plan.captureTicks) && result.status === "complete") {
      const { anchor: expectedAnchor, ...expected } = result;
      let ticks = plan.captureTicks;
      if (!ticks) {
        if (!("gameplay" in result) || !result.gameplay) throw new Error("missing gameplay landmarks");
        const { episodes, stallStart, metrics } = result.gameplay;
        const onset = episodes[0]?.start ?? stallStart;
        const follow = episodes.length ? episodes[0].recovered ?? metrics.elapsedTicks : stallStart + metrics.longestStallTicks;
        ticks = [...new Set([Math.max(0, onset - 12), onset, follow, metrics.elapsedTicks])];
      }
      const visual = fresh(i, ticks);
      const mismatch = firstMismatch(visual.anchor, expectedAnchor, "anchor") ??
        firstMismatch(visual.hashes, cases[i]!.hashes, "hashes") ?? firstMismatch(visual.result, expected, "result");
      if (mismatch || visual.frames.length !== ticks.length || ticks.some(t => !visual.frames.some(f => f.tick === t && f.hash === visual.hashes[t]))) {
        return { status: "diverged", anchor, error: "error" in visual.result ? visual.result.error : `visual replay differs from simulation at ${mismatch ?? "frames"}` };
      }
      captures = visual.frames;
    }
    const trajectory = createHash("sha256").update(JSON.stringify(cases[i]!.hashes)).digest("hex");
    const row = { ...result, trajectory, frames: captures, execution: failure ? "from-start" : "snapshot", forkFailure: failure };
    const base = i - i % plan.variants.length;
    if (base === i || row.status !== "complete" || rows[base]!.status !== "complete") return row;
    const control = cases[base]!;
    const { hashes, policy, variant } = cases[i]!;
    // A witness is the shortest common horizon with unequal world hashes.
    const t = hashes.findIndex((hash, j) => j < control.hashes.length && hash !== control.hashes[j]);
    if (t < 0) return row;
    const variants = [control.variant, variant].map(v => ({ ...v, decision: v.decision && v.decision.tick < t ? v.decision : null }));
    // Reproduction starts before the prefix, so it needs the original store, never a branch's writes.
    const repro = { ...plan, ...(visualRun ? { captureSize: [width, height] } : {}), seeds: [seed], variants, policies: [{ ...policy, inputs: policy.inputs.filter(s => s.tick < t) }],
      maxTicks: t, waitUntil: null, gameplay: null, visual: false, captureTicks: undefined, reads: [], jobs: 1 };
    return { ...row, firstDifference: { tick: anchor.tick + t, control: control.hashes[t], candidate: hashes[t], repro } };
  });
}

process.stdout.write(JSON.stringify(experiment()));
