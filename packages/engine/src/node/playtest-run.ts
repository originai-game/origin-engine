// Runs one playtest file (`tests/*.og.ts`, a bun:test file) for `og test`:
// `bun test` on that file (playtest-files.ts), its runPlaytest calls playing
// the game bundle `og test` built (run-playtest.ts), then one result line
// over every test of the file: the tests and their failures, the checks,
// the frames left unchecked, the missing adapter, and the evidence of a
// failed run. A test that made no assertion fails (the preload).
//
// Simulation-only playtests can run without a renderer. Requested frames
// without a GPU are reported unchecked, never counted as passed.
//
//   bun src/node/playtest-run.ts --file <tests/x.og.ts> --entry <game bundle> [--root <project>] [--out <dir>] [--json] [--result <file>]

import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join, relative, resolve } from "node:path";
import { bunTest, PLAYTEST_ALONE } from "./playtest-files.ts";
import { encodePng } from "./png.ts";

export interface TestFailureLocation {
  readonly file: string;
  readonly line: number;
  readonly col: number;
}

export interface TestRecentEvent {
  readonly tick: number;
  readonly event: string;
  readonly payload: unknown;
}

export interface TestFailureDetail {
  readonly code: string;
  readonly message: string;
  readonly operator?: string;
  readonly expected?: unknown;
  readonly actual?: unknown;
  readonly location?: TestFailureLocation;
  readonly recentEvents?: readonly TestRecentEvent[];
}

export interface TestCaseResult {
  readonly name: string;
  readonly status: "passed" | "failed" | "skipped";
  readonly durationMs: number;
  readonly tick?: number;
  readonly failure?: TestFailureDetail;
  readonly artifacts?: readonly string[];
}

/**
 * What one PNG a `screenshot` step wrote is of, from the `<stem>.shot.json`
 * the engine writes beside it. Two shots that agree on `tick`, `seed`,
 * `cameraSha256`, `inputSha256`, `worldHash` and `engine` are of one state;
 * with the same `pass`, size and `backend` their `sha256` agree where the
 * backend reproduces.
 */
export interface TestShotFacts {
  /** `<suite>/<the shot's path under the suite's output, without pass or extension>`: the same for every pass of one shot. */
  readonly name: string;
  /** The PNG: one of the event's `shots`. */
  readonly path: string;
  /** `final`, the frame as played, or the view the step's `pass=` named. */
  readonly pass: string;
  readonly tick: number;
  /** The og.Rng resource's seed at the tick. */
  readonly seed: string;
  readonly width: number;
  readonly height: number;
  /** `vulkan`, `vulkan-cpu`, `metal`, `dx12` or `webgpu`. */
  readonly backend: string;
  /** The engine's exact source-derived build identity. */
  readonly engine: string;
  /** SHA-256 of the camera's JSON as the shot's `.shot.json` has it: position, target, up, projection, near, far. */
  readonly cameraSha256: string;
  /** SHA-256 of `og-inputs-v1 <inputs> <the engine's 64-bit digest of them>`: every input the run accepted up to the tick. */
  readonly inputSha256: string;
  /** How many inputs that is. */
  readonly inputs: number;
  /** The world's state hash at the tick, 16 hex digits. */
  readonly worldHash: string;
  /** SHA-256 of the PNG file, lowercase hex. */
  readonly sha256: string;
}

export interface TestSuiteResult {
  readonly file: string;
  readonly ok: boolean;
  readonly durationMs: number;
  readonly workerId: number;
  readonly cases: readonly TestCaseResult[];
}

export interface TestReport {
  readonly event: "test";
  readonly ok: boolean;
  readonly host: "native" | "web";
  readonly jobs: number;
  readonly durationMs: number;
  readonly simAbiId: string;
  readonly summary: {
    readonly suites: number;
    readonly cases: number;
    readonly passed: number;
    readonly failed: number;
    readonly skipped: number;
    readonly uncheckedSuites: number;
    readonly uncheckedCount: number;
  };
  readonly suites: readonly TestSuiteResult[];
  readonly shots: readonly string[];
  readonly renderer?: string | null;
  readonly adapterError?: string | null;
  readonly adapterErrors?: readonly string[];
  readonly check?: unknown;
}

declare const Bun: {
  spawn(cmd: string[], o: { cwd?: string; env?: Record<string, string | undefined>; stdin?: "ignore"; stdout?: "pipe"; stderr?: "pipe" }): { exited: Promise<number>; stdout: ReadableStream<Uint8Array>; stderr: ReadableStream<Uint8Array> };
};

const unescapeXml = (s: string) =>
  s
    .replace(/&#(\d+);/g, (_, n) => String.fromCharCode(Number(n)))
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&apos;/g, "'")
    .replace(/&amp;/g, "&");

const xmlAttr = (tag: string, key: string) => new RegExp(`\\s${key}="([^"]*)"`).exec(tag)?.[1];

function parseLiteral(raw: string): unknown {
  const trimmed = raw.trim();
  if (!trimmed) return undefined;
  try {
    return JSON.parse(trimmed);
  } catch {
    return trimmed;
  }
}

export function parseFailureDetail(message: string, body: string, defaultFile: string): TestFailureDetail {
  const combined = `${message}\n${body}`.trim();
  let code = "TEST_ASSERTION_FAILED";
  if (/timed?\s*out|timeout/i.test(combined)) code = "TEST_TIMEOUT";
  else if (/OG9120|access denied|undeclared/i.test(combined)) code = "SIM_ACCESS_DENIED";

  const opMatch = /expect\([^)]*\)\.(?:not\.)?([a-zA-Z0-9_]+)\s*\(/.exec(combined);
  const operator = opMatch?.[1];
  const expMatch = /^\s*Expected:\s*(.+)$/m.exec(combined);
  const actMatch = /^\s*Received:\s*(.+)$/m.exec(combined);
  const expected = expMatch ? parseLiteral(expMatch[1]!) : undefined;
  const actual = actMatch ? parseLiteral(actMatch[1]!) : undefined;

  let location: TestFailureLocation | undefined;
  for (const line of combined.split("\n")) {
    const m = /(?:\(|\s|^)([^\s():]+\.(?:og\.ts|test\.ts|ts|tsx|js)):(\d+):(\d+)\)?/.exec(line);
    if (m) {
      location = { file: m[1]!, line: Number(m[2]), col: Number(m[3]) };
      break;
    }
  }
  if (!location && defaultFile) {
    const lineMatch = /:(\d+):(\d+)/.exec(combined);
    if (lineMatch) location = { file: defaultFile, line: Number(lineMatch[1]), col: Number(lineMatch[2]) };
  }

  return {
    code,
    message: message.trim() || combined.slice(0, 500),
    ...(operator ? { operator } : {}),
    ...(expected !== undefined ? { expected } : {}),
    ...(actual !== undefined ? { actual } : {}),
    ...(location ? { location } : {}),
  };
}

function collectPngs(dir: string, out: string[] = []): string[] {
  if (!existsSync(dir)) return out;
  for (const entry of readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) collectPngs(full, out);
    else if (entry.name.endsWith(".png")) out.push(full);
  }
  return out;
}

function sha256(data: Uint8Array | string): string {
  return createHash("sha256").update(data).digest("hex");
}

/** The facts of every shot under `dir` (a suite's output), by path. */
function collectShotFacts(dir: string, suite: string): TestShotFacts[] {
  const facts: TestShotFacts[] = [];
  const visit = (at: string) => {
    for (const entry of readdirSync(at, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
      const full = join(at, entry.name);
      if (entry.isDirectory()) visit(full);
      else if (entry.name.endsWith(".shot.json")) {
        const path = full.replace(/\.shot\.json$/, ".png");
        if (!existsSync(path)) continue;
        const shot = JSON.parse(readFileSync(full, "utf8")) as { pass: string; tick: number; seed: number; width: number; height: number; backend: string; engine: string; camera: unknown; inputs: number; inputHash: string; worldHash: string };
        const stem = relative(dir, path).split("\\").join("/").replace(/\.png$/, "");
        const passed = `.${shot.pass}`;
        facts.push({
          name: `${suite}/${shot.pass !== "final" && stem.endsWith(passed) ? stem.slice(0, -passed.length) : stem}`,
          path,
          pass: shot.pass,
          tick: shot.tick,
          seed: String(shot.seed),
          width: shot.width,
          height: shot.height,
          backend: shot.backend,
          engine: shot.engine,
          cameraSha256: sha256(JSON.stringify(shot.camera)),
          inputSha256: sha256(`og-inputs-v1 ${shot.inputs} ${shot.inputHash}`),
          inputs: shot.inputs,
          worldHash: shot.worldHash,
          sha256: sha256(readFileSync(path)),
        });
      }
    }
  };
  if (existsSync(dir)) visit(dir);
  return facts;
}

if (import.meta.main) {
  const argv = process.argv.slice(2);
  const opt = (name: string) => {
    const i = argv.indexOf(name);
    return i >= 0 ? argv[i + 1] : undefined;
  };
  const file = opt("--file");
  const entry = opt("--entry");
  const root = opt("--root");
  const resultFile = opt("--result");
  const asJson = argv.includes("--json");
  if (!file || !entry) {
    process.stderr.write("usage: bun src/node/playtest-run.ts --file <tests/x.og.ts> --entry <game bundle> [--root <project>] [--out <dir>] [--json]\n");
    process.exit(2);
  }
  const name = basename(file).replace(/\.og\.ts$/, "");
  const out = resolve(opt("--out") ?? join(root ?? dirname(file), "og-out", "test", name));
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  const t0 = performance.now();

  const results = join(out, ".results.jsonl");
  const junit = join(out, ".junit.xml");
  writeFileSync(results, "");
  const p = Bun.spawn(bunTest(file, out, ["--reporter=junit", `--reporter-outfile=${junit}`]), {
    cwd: root ?? dirname(resolve(file)),
    env: {
      ...process.env,
      OG_PLAYTEST_ENV: JSON.stringify(process.env),
      OG_PLAYTEST_ENTRY: resolve(entry),
      OG_PLAYTEST_ROOT: root ? resolve(root) : "",
      OG_PLAYTEST_OUT: out,
      OG_PLAYTEST_RESULT: results,
    },
    stdin: "ignore",
    stdout: "pipe",
    stderr: "pipe",
  });
  const [code, stdout, stderr] = await Promise.all([p.exited, new Response(p.stdout).text(), new Response(p.stderr).text()]);
  if (code === PLAYTEST_ALONE) process.exit(code);

  // The tests, from the junit report: each case and its structured failure.
  const xml = existsSync(junit) ? readFileSync(junit, "utf8") : "";
  const root0 = /<testsuites\b[^>]*>/.exec(xml)?.[0] ?? "";
  const tests = Number(xmlAttr(root0, "tests") ?? 0);
  const assertionCount = Number(xmlAttr(root0, "assertions") ?? 0);
  const failures: string[] = [];
  const cases: TestCaseResult[] = [];
  for (const m of xml.matchAll(/<testcase\b([^>]*?)(\/>|>([\s\S]*?)<\/testcase>)/g)) {
    const attrs = m[1] ?? "";
    const inner = m[3] ?? "";
    const caseName = unescapeXml(xmlAttr(attrs, "name") ?? "").trim() || name;
    const durationMs = Math.round(Number(xmlAttr(attrs, "time") ?? 0) * 1000);
    const failureMatch = /<(?:failure|error)\b([^>]*)>([\s\S]*?)<\/(?:failure|error)>/.exec(inner)
      ?? /<(?:failure|error)\b([^>]*)\/>/.exec(inner);
    if (failureMatch) {
      const fAttrs = failureMatch[1] ?? "";
      const msg = unescapeXml(xmlAttr(fAttrs, "message") ?? "").trim();
      const body = unescapeXml(failureMatch[2] ?? "").trim();
      failures.push(`${caseName}: ${msg || body.split("\n")[0] || "failed"}`);
      cases.push({
        name: caseName,
        status: "failed",
        durationMs,
        failure: parseFailureDetail(msg, body, file),
      });
    } else if (/<skipped\b/.test(inner)) {
      cases.push({ name: caseName, status: "skipped", durationMs });
    } else {
      cases.push({ name: caseName, status: "passed", durationMs });
    }
  }
  if (tests === 0) {
    const msg = code === 0 ? `${file} has no test: write describe/test from bun:test that awaits runPlaytest` : `${file} does not load: ${(stderr.trim() || stdout.trim()).slice(-2000)}`;
    failures.push(msg);
    cases.push({
      name,
      status: "failed",
      durationMs: Math.round(performance.now() - t0),
      failure: { code: code === 0 ? "TEST_EMPTY_SUITE" : "TEST_LOAD_FAILED", message: msg },
    });
  } else if (code !== 0 && failures.length === 0) {
    const msg = `bun test exited ${code}: ${(stderr.trim() || stdout.trim()).slice(-2000)}`;
    failures.push(msg);
    cases.push({
      name,
      status: "failed",
      durationMs: Math.round(performance.now() - t0),
      failure: { code: "TEST_RUNNER_FAILED", message: msg },
    });
  }
  const ok = code === 0 && tests > 0 && failures.length === 0;

  // What each runPlaytest call reported, and the frames run.frame left unchecked.
  type RunLine = { kind: "run"; out: string; checks: number; frameChecks: number; unchecked: string[]; adapterErrors: string[]; captures: string[]; assertions: { violations: unknown[]; uncovered: unknown[]; required: unknown[]; defaults: unknown[] }; tick?: number; hash?: string; hashes?: string[]; tier?: string; renderer?: string; adapterError?: string | null; warnings?: string[]; netHashes?: string[]; lockstep?: unknown[]; timings?: unknown; runTimings?: Array<{ run: string; out: string; tier: string; build: string; timings: unknown }>; budget?: unknown; restart?: unknown; failed?: boolean; recentEvents?: TestRecentEvent[] };
  type Line = RunLine | { kind: "unchecked"; files: string[] };
  const lines = readFileSync(results, "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l) as Line);
  const runs = lines.filter((l): l is RunLine => l.kind === "run");
  const unchecked = lines.flatMap((l) => (l.kind === "run" ? l.unchecked : l.files));
  const adapterErrors = [...new Set(runs.flatMap((r) => r.adapterErrors))];
  const assertionLog = { violations: runs.flatMap((r) => r.assertions.violations), uncovered: runs.flatMap((r) => r.assertions.uncovered), required: runs.flatMap((r) => r.assertions.required), defaults: runs.flatMap((r) => r.assertions.defaults) };
  const frameChecks = runs.reduce((n, r) => n + r.frameChecks, 0);

  // The evidence of a failed file: each run's world, snapshot and last frame; a passed one keeps none.
  // When runPlaytest itself rejected, its runs are the failure; otherwise any run may be.
  const failedRuns = runs.filter((r) => r.failed);
  const evidence = new Set((ok ? [] : failedRuns.length > 0 ? failedRuns : runs).flatMap((r) => r.captures));
  const failureCaptures: Array<{
    run: string;
    tick: number | null;
    world: string | null;
    snapshot: string | null;
    frame: { status: "captured"; path: string } | { status: "unavailable"; reason: string };
    files: Array<{ path: string; tick: number | null; what: "compared" | "reference" | "last" | "world" | "snapshot" }>;
  }> = [];
  for (const dir of runs.flatMap((r) => r.captures)) {
    if (!evidence.has(dir)) {
      rmSync(dir, { recursive: true, force: true });
      continue;
    }
    const world = join(dir, "world.json"), snapshot = join(dir, "world.ogsave");
    // The world's last tick: the tick its dump, its save and its last frame show.
    let last: number | null = null;
    try {
      last = (JSON.parse(readFileSync(world, "utf8")) as { tick: number }).tick;
    } catch {
      last = null;
    }
    let frame: { status: "captured"; path: string } | { status: "unavailable"; reason: string } = { status: "unavailable", reason: "no renderer or no completed frame" };
    const raw = join(dir, "frame.rgba");
    try {
      if (existsSync(raw)) {
        const bytes = readFileSync(raw);
        if (bytes.length > 0) {
          if (bytes.length < 8) throw new Error("truncated frame header");
          const header = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
          const width = header.getUint32(0, true), height = header.getUint32(4, true);
          if (width === 0 || height === 0 || bytes.length !== 8 + width * height * 4) throw new Error("invalid frame dimensions");
          // Named for its tick: the last tick's frame, never a frame check's own (those are <check>@<tick>.png).
          const path = join(dir, `last@${last ?? "end"}.png`);
          writeFileSync(path, encodePng({ width, height, rgba: bytes.subarray(8) }));
          frame = { status: "captured", path };
        }
      }
    } catch (error) {
      frame = { status: "unavailable", reason: error instanceof Error ? error.message : String(error) };
    } finally {
      rmSync(raw, { force: true });
    }
    if (!existsSync(dir)) continue;
    // Every file of the evidence with the tick it shows: each failed frame check's compared frame
    // (`<check>@<tick>.png`) and its reference (`.reference.png`), then the world's last tick.
    const files: Array<{ path: string; tick: number | null; what: "compared" | "reference" | "last" | "world" | "snapshot" }> = [];
    for (const f of readdirSync(dir).sort()) {
      const m = /^(.+)@(\d+)(\.reference)?\.png$/.exec(f);
      if (m && m[1] !== "last") files.push({ path: join(dir, f), tick: Number(m[2]), what: m[3] ? "reference" : "compared" });
    }
    if (frame.status === "captured") files.push({ path: frame.path, tick: last, what: "last" });
    if (existsSync(world)) files.push({ path: world, tick: last, what: "world" });
    if (existsSync(snapshot)) files.push({ path: snapshot, tick: last, what: "snapshot" });
    failureCaptures.push({ run: dirname(dir), tick: last, world: existsSync(world) ? world : null, snapshot: existsSync(snapshot) ? snapshot : null, frame, files });
  }

  const shots = collectPngs(out);
  const shotFacts = collectShotFacts(out, name);
  const first = runs[0];
  const recentEvents = runs.flatMap((r) => r.recentEvents ?? []).slice(-10);
  const enrichedCases: TestCaseResult[] = cases.map((c) => {
    if (c.status !== "failed" || !c.failure) return first?.tick !== undefined ? { ...c, tick: first.tick } : c;
    const artifacts = failureCaptures.flatMap((fc) => fc.files.map((f) => f.path));
    return {
      ...c,
      ...(first?.tick !== undefined ? { tick: first.tick } : {}),
      failure: {
        ...c.failure,
        ...(recentEvents.length > 0 ? { recentEvents } : {}),
      },
      ...(artifacts.length > 0 ? { artifacts } : {}),
    };
  });

  const durationMs = +(performance.now() - t0).toFixed(0);
  const status = !ok ? "failed" : unchecked.length > 0 ? "unchecked" : "passed";
  const line = {
    playtest: name,
    event: "playtest",
    file,
    ok,
    status,
    tests,
    // Every expect() the file's tests made, runPlaytest's own among them.
    checks: assertionCount,
    frameChecks,
    unchecked,
    uncheckedCount: unchecked.length,
    adapterErrors,
    failures,
    cases: enrichedCases,
    shots,
    // One per PNG a `screenshot` step wrote: what the frame is of (TestShotFacts).
    shotFacts,
    failureCaptures,
    out,
    ms: durationMs,
    durationMs,
    assertions: assertionLog,
    runs: runs.length,
    // Every process each runPlaytest call ran, in order, with its own timings: `timings` below is the first's.
    runTimings: runs.flatMap((r) => r.runTimings ?? []),
    ...(first ? { tick: first.tick, hash: first.hash, hashes: first.hashes, tier: first.tier, renderer: first.renderer, adapterError: first.adapterError, warnings: first.warnings, timings: first.timings ?? null, ...(first.budget ? { budget: first.budget } : {}), ...(first.restart ? { restart: first.restart } : {}), ...(first.netHashes ? { netHashes: first.netHashes, lockstep: first.lockstep } : {}) } : {}),
  };
  if (resultFile) {
    mkdirSync(dirname(resolve(resultFile)), { recursive: true });
    writeFileSync(resultFile, JSON.stringify(line) + "\n");
  }
  // bun test's own report (each test, each failure's diff) goes to stderr, so stdout stays the result.
  process.stderr.write(stdout + stderr);
  if (asJson) process.stdout.write(JSON.stringify(line) + "\n");
  else {
    process.stdout.write(`${!ok ? "FAIL" : unchecked.length > 0 ? "UNCHECKED" : "PASS"} ${name} (${tests} tests, ${assertionCount} checks, ${unchecked.length} GPU frame/expectation checks unchecked, ${line.ms} ms)\n`);
    for (const f of failures) process.stdout.write(`  - ${f.split("\n").slice(0, 8).join("\n    ")}\n`);
    for (const capture of failureCaptures) {
      for (const f of capture.files.filter((f) => f.what === "compared")) process.stdout.write(`  compared frame (tick ${f.tick}): ${f.path}\n`);
      process.stdout.write(`  evidence at the last tick${capture.tick === null ? "" : ` (${capture.tick})`}: ${capture.world ?? "world unavailable"}; ${capture.frame.status === "captured" ? capture.frame.path : capture.frame.reason}\n`);
    }
    // An entry that gives its own reason (a budget, a restart) ends in it; a bare file is a frame no renderer drew.
    for (const u of unchecked) process.stdout.write(`  ~ ${u.endsWith("unchecked") ? u : `${u}: no renderer, frame unchecked`}\n`);
    for (const u of assertionLog.uncovered as Array<{ run: string; kind: string; name: string; key?: string }>) process.stdout.write(`  ? ${u.run}: ${u.kind} '${u.name}'${u.key !== undefined ? ` [${u.key}]` : ""} never fired\n`);
  }
  process.exit(ok ? 0 : 1);
}
