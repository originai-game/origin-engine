// `og run --device chrome` end to end: the og binary cooks and exports a
// project's publish build (tests/fixtures/sprite-2d by default), serves it
// with COOP/COEP on 127.0.0.1, opens it in headless Chrome over the
// DevTools protocol, taps the play gate and
// times the first frame and the played frames. Checked: the report and
// device.json exist; the first frame is after navigation; the display
// interval and engine work percentiles are positive and ordered; the device
// section has the user agent, DPR, viewport, cores and the tier; the page
// was cross-origin isolated and the server sent COOP/COEP on the page and
// the wasm. The run lands on WebGPU. A Chrome path that does not exist is refused in one
// line, exit 1.
//
// --safari runs `og run --device safari` (this Mac's Safari over
// safaridriver) instead, with the same checks.
//
//   bun tests/web/device.ts [--project <dir>] [--out <dir>] [--chrome <path> | --safari] [--seconds N]
//
// --project (relative to the repository) runs another project's publish
// build instead (tests/fixtures/scene-handoff on a GPU host, say), whose
// default output is dist/test-device/<project's name>. The default is light
// because the test checks the tool's report, not a scene's cost: SwiftShader,
// headless Chrome's WebGPU on Linux, draws a 3D game at about 2-3 s a
// frame (real since 326710182), so a GPU-less host plays no frame in 3 s.
//
// Writes <out>/webgpu/{report.md,device.json} and
// <out>/device-result.json (default dist/test-device). Exits 1 when a check
// fails. A missing Chrome is an error (cdp.ts chromePath), never a skip.

import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chromePath } from "./cdp.ts";
import { ogBin, readProject } from "../../src/node/project.ts";

declare const Bun: {
  spawnSync(cmd: string[], o: { cwd: string; env: Record<string, string | undefined>; stdout: "pipe"; stderr: "pipe" }): { exitCode: number; stdout: Uint8Array; stderr: Uint8Array };
};

const args = process.argv.slice(2);
const opt = (name: string) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);
const pkg = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const repo = join(pkg, "..", "..");
const projectRel = opt("--project");
const out = resolve(opt("--out") ?? join(pkg, "dist", "test-device", ...(projectRel ? [projectRel.split("/").pop()!] : [])));
const seconds = opt("--seconds") ?? "3";
const safari = args.includes("--safari");
const target = safari ? "safari" : "chrome";
const chrome = safari ? "" : chromePath(args);
const og = ogBin();
const project = join(repo, projectRel ?? join("tests", "fixtures", "sprite-2d"));

let failures = 0;
const checks: Array<{ check: string; ok: boolean; detail?: unknown }> = [];
function check(ok: boolean, what: string, detail?: unknown) {
  checks.push({ check: what, ok, ...(ok && detail === undefined ? {} : { detail }) });
  if (!ok) failures++;
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${!ok && detail !== undefined ? `: ${JSON.stringify(detail).slice(0, 400)}` : ""}`);
}

const run = (extra: string[]) => {
  const r = Bun.spawnSync([og, "run", "--device", target, project, ...(safari || extra.includes("--chrome") ? [] : ["--chrome", chrome]), "--seconds", seconds, ...extra], {
    cwd: repo,
    env: { ...process.env, OG_ENGINE_PACKAGE: pkg },
    stdout: "pipe",
    stderr: "pipe",
  });
  const decode = (b: Uint8Array) => new TextDecoder().decode(b);
  return { code: r.exitCode, stdout: decode(r.stdout), stderr: decode(r.stderr) };
};

interface Stats {
  count: number;
  mean: number;
  p50: number;
  p95: number;
  p99: number;
  max: number;
}
interface DeviceReport {
  target: string;
  findings: Array<{ measure: string; detail: string; fix: string }>;
  fps: number;
  measured: {
    boot: { at?: number; present?: number; parallel?: number; tracks?: Record<string, { finishedMs: number }> } | null;
    pipelines: { label: string; asked: number; made: number | null }[];
    firstFrameMs: number;
    readyMs: number;
    startMs: number;
    tapped: boolean;
    tier: string;
    adapter: string;
    frames: number;
    ticks: number;
    inputs: number;
    interval: Stats;
    stalls: { tick: number; interval: number }[];
    work: Stats;
    device: { userAgent: string; dpr: number; viewport: { width: number; height: number }; hardwareConcurrency: number | null; crossOriginIsolated: boolean; isSecureContext: boolean };
  };
  served: Record<string, Record<string, string>>;
}

const ordered = (s: Stats) => s.count > 0 && s.p50 > 0 && s.p50 <= s.p95 && s.p95 <= s.p99 && s.p99 <= s.max && s.mean > 0;

const results: Record<string, unknown> = {};
for (const [name, extra, tiers] of [
  ["webgpu", [] as string[], ["webgpu"]],
] as const) {
  const dir = join(out, name);
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  const inputs = join(out, "inputs.json");
  writeFileSync(inputs, JSON.stringify(["down", "up"].map((action, i) => ({ ms: i * 100, event: { kind: "key", key: "KeyW", action } }))));
  const r = run(["--out", dir, "--inputs", inputs, ...extra]);
  check(r.code === 0, `${name}: og run --device ${target} exits 0`, r.stderr.trim().split("\n").slice(-4));
  check(new RegExp(`^og run --device ${target}: \\S+ on [^,\\s]+/[^,\\s]+( \\(software\\))?, first frame \\d+ ms, frame p50 [\\d.]+ / p95 [\\d.]+ / p99 [\\d.]+ ms`, "m").test(r.stdout), `${name}: prints the summary line`, r.stdout);
  check(/serving .* at http:\/\/127\.0\.0\.1:\d+\/.*\(COOP\/COEP\)/.test(r.stderr), `${name}: prints the URLs it serves`, r.stderr.split("\n")[0]);
  const json = join(dir, "device.json");
  check(existsSync(join(dir, "report.md")) && existsSync(json), `${name}: report.md and device.json written`);
  if (!existsSync(json)) continue;
  const d = JSON.parse(readFileSync(json, "utf8")) as DeviceReport;
  const m = d.measured;
  check(m.boot?.at !== undefined && m.boot.at > 0 && m.boot.present !== undefined && m.boot.present >= 0,
    `${name}: the worker recorded its first frame and presentation phase`, m.boot);
  check(["wasm", "gpu", "bundle", "basis"].every(id =>
    (m.boot?.tracks?.[id]?.finishedMs ?? Infinity) <= (m.boot?.parallel ?? -1) + 0.5),
    `${name}: all four boot tracks finished inside the rounded parallel phase`, m.boot);
  check(Array.isArray(m.pipelines) && m.pipelines.every(p => typeof p.label === "string" && p.asked >= 0 && (p.made === null || p.made >= p.asked)),
    `${name}: pipeline completions follow their requests on the worker clock`, m.pipelines?.length);
  check(m.inputs === 2, `${name}: the publish build accepted both key events`, m.inputs);
  results[name] = { tier: m.tier, adapter: m.adapter, firstFrameMs: m.firstFrameMs, interval: m.interval, work: m.work, fps: d.fps, findings: d.findings.map((f) => f.measure) };
  const tap = readProject(project)?.publish.gate !== "none";
  check(m.tapped === tap && m.firstFrameMs > 0 && m.readyMs > 0 && m.startMs >= (tap ? m.firstFrameMs : m.readyMs),
    `${name}: play starts after ${tap ? "the first frame and tap" : "ready without a tap"}`,
    { firstFrameMs: m.firstFrameMs, readyMs: m.readyMs, startMs: m.startMs, tapped: m.tapped });
  check((tiers as readonly string[]).includes(m.tier), `${name}: tier ${m.tier}`, tiers);
  const software = process.env.OG_WEB_GPU !== "nvidia";
  check(/^[^/\s]+\/[^/\s]+( \(software\))?$/.test(m.adapter) && (safari || process.platform !== "linux" || m.adapter.endsWith(" (software)") === software), `${name}: the times name their adapter (${m.adapter})`, m.adapter);
  check(ordered(m.interval) && m.interval.count === m.frames, `${name}: display interval p50 ≤ p95 ≤ p99 ≤ max, all > 0`, m.interval);
  check(m.stalls.every(s => s.interval > 50 && s.tick >= 0) && (m.interval.max > 50) === (m.stalls.length > 0), `${name}: stalls include the worst interval above 50 ms`, m.stalls);
  check(ordered(m.work), `${name}: engine work p50 ≤ p95 ≤ p99 ≤ max, all > 0`, m.work);
  check(m.ticks > 0 && d.fps > 0, `${name}: the game ticked while timed`, { ticks: m.ticks, fps: d.fps });
  const dev = m.device;
  if (!safari) check(dev.viewport.width === 1280 && dev.viewport.height === 720, `${name}: the page gets the requested viewport`, dev.viewport);
  check((safari ? /Version\/[\d.]+ Safari\//.test(dev.userAgent) && !/Chrome\//.test(dev.userAgent) : /Chrome\//.test(dev.userAgent)) && dev.dpr > 0 && dev.viewport.width > 0 && dev.viewport.height > 0 && (dev.hardwareConcurrency ?? 0) > 0, `${name}: device info (user agent, DPR, viewport, cores)`, dev);
  check(dev.crossOriginIsolated && dev.isSecureContext, `${name}: the page is cross-origin isolated in a secure context`, dev);
  const page = d.served["/"] ?? {};
  // The engine module the page loaded, by its content-hashed name: the lanes module where it was cross-origin isolated, the single-threaded one elsewhere.
  const wasm = Object.entries(d.served).find(([p]) => /^\/origin-engine(-lanes)?_bg\.[0-9a-f]{12}\.wasm$/.test(p))?.[1] ?? {};
  check(
    page["cross-origin-opener-policy"] === "same-origin" && page["cross-origin-embedder-policy"] === "require-corp" && wasm["cross-origin-embedder-policy"] === "require-corp",
    `${name}: COOP/COEP served on the page and the wasm`,
    d.served,
  );
  check(d.findings.every((f) => f.fix.length > 0), `${name}: a fix per finding`, d.findings);
}

// A missing prerequisite: one line naming the fix, exit 1 (Chrome's; the Chrome lane checks it).
if (!safari) {
  const r = run(["--out", join(out, "refused"), "--chrome", join(out, "no-such-chrome")]);
  const lines = r.stderr.trim().split("\n").filter((l) => l.startsWith("og run --device: ") && !l.includes("serving"));
  check(r.code === 1 && lines.length === 1 && /no Chrome at .*: point --chrome/.test(lines[0]!), "a missing Chrome: exit 1 and one line naming the fix", r.stderr);
}

mkdirSync(out, { recursive: true });
writeFileSync(join(out, "device-result.json"), JSON.stringify({ project: project.slice(repo.length + 1), device: target, chrome, seconds: Number(seconds), results, checks, failures }, null, 1) + "\n");
console.log(`${failures === 0 ? "ok" : "FAIL"}: ${checks.length - failures}/${checks.length} checks; ${join(out, "device-result.json")}`);
process.exit(failures === 0 ? 0 : 1);
