import { spawnSync } from "node:child_process";
import type { Gameplay, GameplayTrace } from "../node/gameplay.ts";
import type { LocalDocument } from "../platform-local.ts";
import type { Influence } from "./influence.ts";
import { isolated, type Isolation } from "./isolation.ts";

export type KeyStep = { tick: number; key: string; down: boolean };
export type Policy = {
  name: string;
  instrument: Variant["sets"];
  inputs: KeyStep[];
  feedback: null | { target: string; key: string; below: number; delayTicks: number; everyTicks: number | null; missRate: number };
};
export type Variant = {
  name: string;
  sets: { target: string; value: unknown }[];
  tablePatches: { table: string; row: string; values: Record<string, unknown> }[];
  commands: string | null;
  decision: KeyStep | null;
};

export type Player = Pick<Policy, "name"> & Partial<Policy>;
export type Change = Pick<Variant, "name"> & Partial<Variant>;
export type Field = { table: string; row: string; field: string };
export type Frame = { tick: number; hash: string; png: string; tier: string };
export type Scenario = {
  visual?: boolean;
  /** Explicit branch-relative hardware frames, replacing automatic landmarks. */
  captureTicks?: number[] | undefined;
  captureSize?: [number, number];
  /** In-memory platform keys and revisions. Pass {} to collect a fresh store. */
  store?: LocalDocument["store"];
  /** Numeric facts.* or probe paths sampled before and after each step. */
  track?: string[];
  reads?: string[];
  tuning?: Field[];
  prefix?: string;
  commands?: string;
  anchor?: { tick: number } | { event: string; occurrence?: number; limit: number };
  maxTicks: number;
  gameplay: Pick<Gameplay, "goal" | "progress"> & {
    maxStallTicks?: number;
    risk?: Pick<NonNullable<Gameplay["risk"]>, "target" | "below"> & Partial<NonNullable<Gameplay["risk"]>>;
  };
};
export type Trial = {
  seed: number; ok: boolean; error?: string; violations: number; uncovered: number;
  numeric: Record<string, number>; booleans: Record<string, boolean>;
  evidence: {
    trajectory?: string;
    store?: LocalDocument["store"];
    changes?: { tick: number; target: string; before: number; after: number; events: string[] }[];
    /** Absolute world tick at the start of the step, unlike changes.tick. */
    events?: { tick: number; event: string; entity: string | null; payload: Record<string, unknown> }[];
    frames?: Frame[];
    tuning?: number[];
    anchor: { hash: string; bundleSha256: string; tick: number; storeSha256?: string };
    hash: string; execution: string; gameplay: ReturnType<GameplayTrace["report"]>;
  };
};
export type Experiment = (plan: Scenario & { seeds: number[]; policies: Player[]; variants: Change[] }) =>
  { name: string; policy: string; seeds: Trial[] }[];

function hostEnvironment() {
  const env: Record<string, string | undefined> = {};
  for (const key of ["PATH", "HOME", "TMPDIR", "TEMP", "SystemRoot", "OG_ENGINE_PACKAGE", "OG_RENDERER", "OG_GFX_BACKEND", "VK_ICD_FILENAMES", "LD_LIBRARY_PATH"]) env[key] = process.env[key];
  return env;
}

function invoke(project: string, og: string | Isolation, args: string[], input?: string) {
  const host = typeof og === "string" ? { command: og, args, env: hostEnvironment() } : isolated(project, og, args);
  return spawnSync(host.command, host.args, { ...(input === undefined ? {} : { input }), encoding: "utf8", env: host.env, maxBuffer: 128 << 20,
    ...(typeof og === "string" ? {} : { timeout: 180_000 }) });
}

export function projectTests(project: string, og: string | Isolation) {
  const run = invoke(project, og, ["test", "--project", project, "--json", "--require-checked"]);
  if (run.error) throw run.error;
  const report = run.stdout.trim().split("\n").filter(Boolean).map(line => JSON.parse(line)).find(r => r.event === "test");
  return { passed: run.status === 0 && report?.ok === true && report.summary.uncheckedCount === 0 && report.summary.skipped === 0,
    summary: report?.summary ?? null, failed: report?.suites.filter((s: { ok: boolean }) => !s.ok).map((s: { file: string }) => s.file) ?? [] };
}

export function experimentReport(project: string, og: string | Isolation, plan: Parameters<Experiment>[0] & { influence?: boolean }):
  { variants: ReturnType<Experiment>; influence?: Influence[] } {
  const run = invoke(project, og, ["experiment", "--project", project, "--json", "--input", "-"], JSON.stringify(plan));
  if (run.error) throw run.error;
  if (run.status !== 0) {
    // stdout can include the entire input store. Only forward a diagnostic.
    const failure = run.stdout.trimStart().startsWith("{") ? JSON.parse(run.stdout) : null;
    const trial = failure?.variants?.flatMap((row: { seeds: Trial[] }) => row.seeds).find((t: Trial) => !t.ok);
    const detail = trial?.error ?? failure?.error?.message ?? run.stderr ?? run.signal;
    throw new Error(`experiment failed: ${plan.store ? "store-backed trial failed" : String(detail).slice(0, 1600)}`);
  }
  const result = JSON.parse(run.stdout);
  if (!result.ok) throw new Error("incomplete experiment");
  return result;
}

/** Run a checked experiment from an author script. Model credentials stay in the parent. */
export function nativeExperiment(project: string, og: string | Isolation = "og"): Experiment {
  return plan => experimentReport(project, og, plan).variants;
}

export function anchorOf(run: Trial) {
  if (!run.ok) throw new Error(run.error ?? "invalid trial");
  const { hash, bundleSha256, tick, storeSha256 } = run.evidence.anchor;
  return JSON.stringify([run.seed, hash, bundleSha256, tick, storeSha256]);
}
