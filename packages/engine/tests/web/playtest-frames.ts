// A project's playtest in a browser: its dev web export's engine Worker in
// headless Chrome on WebGPU (the engine's only web tier) at the playtest's
// size, DPR 1, driven as `og run --commands` drives the native host, one
// `frame` of one tick and one render at a time, so TAA, motion blur and
// particles see every frame a native run sees. It proves the export plays
// the playtest's script in the browser and writes its frames for a person to
// look at; no frame is compared with a stored picture.
//
// The script is the playtest's own (--playtest <file>, relative to
// --project <dir>, itself relative to the repository; one runPlaytest call),
// so a retimed playtest moves its browser frames with it: its setup at tick
// 0, its commands without its screenshots, `quit`, `expect:frame` and
// `dump_*`, and each `<t>:screenshot:<file>` a capture at tick round(60 t).
// One process of the game's own seed: a playtest with `then`, `room` or
// `seed` is refused.
//
// The page (driven.page.ts) starts the export's game.js with no gate and no
// clock. First the Worker gets `call("probe", "commands", {…})` with an
// object and must answer the probe's refusal (it once trapped the wasm),
// then runs the script.
//
//   bun tests/web/playtest-frames.ts --project <dir> --playtest <file> [--out <dir>] [--size WxH] [--tier compat] [--time <n>] [--print]
//     [--chrome <path> | --firefox [<path>] | --android [<serial>] | --safari]
//   make web-reference                        the lane (its terrain and scene groups)
//
// Exits 1 when the engine does not start, the probe does not refuse, the
// script is not scheduled or a `frame` call is refused, a screenshot is not
// captured at the canvas size or is blank (one colour over the whole frame:
// png.ts `blankFrame`, og-tests' `broken_frame`), the engine stopped (the
// shell's error: a trap, a panic, a failing system), the Worker's console
// said an error (its WebGPU device's validation errors and loss,
// src/web/worker/device.ts) or the page threw.
//
// --size WxH drives another canvas size (default the playtest's, else
// 1280x720). --print prints the script and shots it would run and exits,
// with no cook, export or browser. --tier compat makes the renderer for its
// compatibility tier (og-render Tier::Compat, compatibility mode's limits and
// ceiling) on whatever adapter the browser gives. --time <n> then drives n
// more frames after the last shot and reports the wall time of each `frame`
// call (one tick, one render submitted: median and p95) and of the n frames
// plus one capture, whose readback waits for the GPU to finish them (the
// frame time with the GPU's work, amortised), as `frameMs`.
//
// Writes <out>/<browser>/<shot>.png and playtest-frames-<browser>.json
// (default dist/test-playtest-frames/<the project's name>; on an error, with
// the engine's last log lines). The browser is Chrome (cdp.ts: a missing one
// is an error), Firefox with --firefox [<path>] (bidi.ts; WebGPU opens a
// window), Chrome on an Android phone with --android [<serial>] (cdp.ts
// Browser.android) or Safari with --safari (webdriver.ts); --tier compat adds
// -compat to its name.

import { mkdirSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { settingsOf, webBuild } from "../../src/node/web-build.ts";
import { readProject } from "../../src/node/project.ts";
import { adapterName } from "../../src/web/webgpu.ts";
import { collectPlaytests } from "../../src/node/playtest-files.ts";
import { androidOf, Browser, chromePath } from "./cdp.ts";
import { Firefox, firefoxPath } from "./bidi.ts";
import { Safari, safariDriverPath } from "./webdriver.ts";
import { serve } from "./serve.ts";
import { cookProject } from "../support/og-bin.ts";
import { blankFrame, decodePng } from "../support/png.ts";

declare const Bun: {
  build(o: { entrypoints: string[]; target: string; format: string }): Promise<{ success: boolean; logs: unknown[]; outputs: Array<{ text(): Promise<string> }> }>;
};

const args = process.argv.slice(2);
const opt = (name: string) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);
const here = dirname(fileURLToPath(import.meta.url));
const pkg = join(here, "..", "..");
const repo = join(pkg, "..", "..");
const projectArg = opt("--project");
const playtestArg = opt("--playtest");
if (!projectArg || !playtestArg) throw new Error("write --project <dir> (relative to the repository) and --playtest <file> (relative to the project)");
const project = join(repo, projectArg);
const android = androidOf(args);
const safari = args.includes("--safari") ? safariDriverPath(args) : undefined;
if (opt("--tier") !== undefined && opt("--tier") !== "compat") throw new Error(`--tier ${opt("--tier")}: the only tier to ask for is compat`);
const compat = opt("--tier") === "compat";
/** What drew the frames: the browser, and the renderer's compatibility tier when asked for. */
const label = `${android ? "chrome-android" : safari ? "safari" : args.includes("--firefox") ? "firefox" : "chrome"}${compat ? "-compat" : ""}`;
const work = join(pkg, "dist", "test-playtest-frames");
const out = resolve(opt("--out") ?? join(work, basename(project)));
const TICK_RATE = 60;

/** The playtest's script and its shots, each captured at the tick its `screenshot` runs at. */
const playtest = await (async () => {
  const file = resolve(project, playtestArg);
  // The file's one runPlaytest call: its script, collected without playing it.
  const descs = await collectPlaytests(file, project);
  if (descs.length !== 1) throw new Error(`${file} plays ${descs.length} scripts: the page takes a playtest file with one runPlaytest call`);
  const desc = descs[0]!;
  // One fresh process on the game's own seed: what the page runs.
  for (const k of ["then", "room", "seed"] as const) if (desc[k] !== undefined) throw new Error(`${playtestArg} sets ${k}: the page runs one process of the game's own seed`);
  // Its setup (what a host does before the first tick) first, at tick 0.
  const script: string[] = (desc.setup ?? "").split(";").filter(Boolean).map((s) => `0:${s}`);
  const shots: Array<{ name: string; tick: number }> = [];
  for (const step of desc.commands.split(";")) {
    const [at, action, ...rest] = step.split(":");
    if (action === "screenshot") shots.push({ name: rest[0]!.replace(/\.png$/, ""), tick: Math.round(Number(at) * TICK_RATE) });
    // An `expect:frame` reads its picture from the project, which a web host has only when it fetched it.
    else if (action !== "quit" && !action!.startsWith("dump_") && !(action === "expect" && rest[0] === "frame")) script.push(step);
  }
  if (shots.length === 0) throw new Error(`${playtestArg} takes no screenshot: the page has no frame to capture`);
  return { script: script.join(";"), shots, size: desc.size };
})();
const [WIDTH, HEIGHT] = (opt("--size") ?? playtest.size ?? "1280x720").split("x").map(Number) as [number, number];
if (!(WIDTH > 0 && HEIGHT > 0)) throw new Error(`--size ${opt("--size")}: write WIDTHxHEIGHT`);
const SCRIPT = playtest.script;
const SHOTS = playtest.shots;
if (args.includes("--print")) {
  console.log(JSON.stringify({ project: project.slice(repo.length + 1), size: `${WIDTH}x${HEIGHT}`, script: SCRIPT, shots: SHOTS.map((s) => `${s.name}@${s.tick}`) }, null, 1));
  process.exit(0);
}
const firefox = args.includes("--firefox") ? firefoxPath(args) : undefined;
const chrome = firefox || android || safari ? "" : chromePath(args);

cookProject(project, repo);
const dist = join(work, "export", basename(project));
const built = await webBuild(project, join(project, "src", "main.ts"), dist, false, settingsOf(project));
if (!built.ok) throw new Error(built.reason);

const page = await Bun.build({ entrypoints: [join(here, "driven.page.ts")], target: "browser", format: "esm" });
if (!page.success) throw new Error(page.logs.map(String).join("\n"));
writeFileSync(join(dist, "driven-page.js"), await page.outputs[0]!.text());
const html = `<!doctype html><html><head><meta charset="utf-8"><title>playtest frames</title>
<style>html,body{margin:0;background:#14161b}canvas{display:block;width:${WIDTH}px;height:${HEIGHT}px}</style></head>
<body><canvas></canvas><script type="module" src="/game/driven-page.js"></script></body></html>`;
const server = serve({ dist, isolate: true, extra: { "/playtest-frames.html": html } });
const browser = firefox
  ? await Firefox.launch({ firefox, headless: false })
  : safari
    ? await Safari.launch({ driver: safari, width: WIDTH, height: HEIGHT })
    : await Browser.from(args, { chrome, width: WIDTH, height: HEIGHT, reverse: [server.port] });
const log: string[] = [];
const dir = join(out, label);
mkdirSync(dir, { recursive: true });
const result: Record<string, unknown> = { browser: label, size: `${WIDTH}x${HEIGHT}`, script: SCRIPT, shots: {} as Record<string, unknown> };
if (browser instanceof Browser && browser.device) result["device"] = browser.device;
let failures = 0;
const t0 = performance.now();
let tab: Awaited<ReturnType<typeof browser.open>> | undefined;
try {
  tab = await browser.open("about:blank", log);
  await tab.send("Emulation.setDeviceMetricsOverride", { width: WIDTH, height: HEIGHT, deviceScaleFactor: 1, mobile: false });
  await tab.send("Page.navigate", { url: `http://127.0.0.1:${server.port}/playtest-frames.html?project=${encodeURIComponent(JSON.stringify(readProject(project)?.startup ?? {}))}${compat ? "&tier=compat" : ""}` });
  await tab.until("globalThis.__og_shell__ || globalThis.__og_shell_error__", 90_000);
  const failed = await tab.eval<string | undefined>("globalThis.__og_shell_error__");
  if (failed) throw new Error(`the engine did not start: ${failed}\n${(await tab.eval<string[]>("globalThis.__og_log__ ?? []")).slice(-20).join("\n")}`);
  result["renderer"] = await tab.eval<string>("__og_shell__.tier");
  const adapterInfo = await tab
    .eval<Parameters<typeof adapterName>[0]>(
      `navigator.gpu.requestAdapter({ powerPreference: "high-performance", featureLevel: "compatibility" }).then((a) => a && a.info && { vendor: a.info.vendor, architecture: a.info.architecture, isFallbackAdapter: a.info.isFallbackAdapter }).catch(() => null)`,
    )
    .catch(() => null);
  result["adapter"] = adapterName(adapterInfo);
  result["software"] = Boolean(adapterInfo?.isFallbackAdapter);
  // The encodings the bundle's Basis textures reached the renderer in (bc7+bc5, astc4x4, etc2+eacrg11, rgba8).
  result["textureFormat"] = await tab.eval<string | null>("__og_shell__.ready.textureFormat");
  result["textures"] = await tab.eval<number>("__og_shell__.ready.textures");
  // A wrong argument through the Worker's call is answered with the probe's
  // error (it used to trap the wasm), and the same Worker runs the script.
  const refused = await tab.eval<string>(`__og_shell__.call("probe", "commands", { script: ${JSON.stringify(SCRIPT)} }).then((v) => "answered " + JSON.stringify(v), (e) => String(e && e.message || e))`);
  if (refused !== "probe.commands: script must be a string, not object") throw new Error(`commands with an object: ${refused}`);
  result["refused"] = refused;
  const scheduled = await tab.eval<{ scheduled?: number } | null>(`__og_shell__.call("probe", "commands", ${JSON.stringify(SCRIPT)})`);
  if (!scheduled?.scheduled) throw new Error(`the playtest's script was not scheduled: ${JSON.stringify(scheduled)}`);
  // One tick and one rendered frame per call, as og run does natively, so
  // TAA, motion blur and particles see every frame a native run sees.
  const frames = await tab.eval<number>(`(async () => {
    const shell = globalThis.__og_shell__;
    const ticks = ${JSON.stringify(SHOTS.map((s) => s.tick))};
    const shots = [];
    let tick = 0;
    for (const want of ticks) {
      while (tick < want) {
        const answer = await shell.call("frame", 1000 / ${TICK_RATE});
        if (!answer || answer.ok === false) throw new Error("frame refused at tick " + tick + ": " + JSON.stringify(answer));
        tick = answer.tick ?? tick + 1;
      }
      globalThis.__og_shots__ = shots;
      // The web's capture is deferred: null means the frame's readback has
      // not landed yet, ask again; the clock is held,
      // so no tick passes between the asks.
      let shot = await shell.probe("capture", { width: ${WIDTH}, height: ${HEIGHT} });
      for (let again = 0; !shot && again < 240; again++) {
        await new Promise((r) => setTimeout(r, 16));
        shot = await shell.probe("capture", { width: ${WIDTH}, height: ${HEIGHT} });
      }
      shots.push(shot);
    }
    globalThis.__og_shots__ = shots;
    return tick;
  })()`);
  result["ticks"] = frames;
  const timed = Number(opt("--time") ?? 0);
  if (timed > 0) {
    const t = await tab.eval<{ each: number[]; total: number }>(`(async () => {
      const shell = globalThis.__og_shell__;
      const each = [];
      const start = performance.now();
      for (let i = 0; i < ${timed}; i++) {
        const t = performance.now();
        const answer = await shell.call("frame", 1000 / ${TICK_RATE});
        if (!answer || answer.ok === false) throw new Error("frame refused: " + JSON.stringify(answer));
        each.push(performance.now() - t);
      }
      await shell.probe("capture", { width: ${WIDTH}, height: ${HEIGHT} });
      return { each, total: performance.now() - start };
    })()`);
    const sorted = [...t.each].sort((a, b) => a - b);
    const at = (q: number) => +sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))]!.toFixed(2);
    const frameMs = { frames: timed, median: at(0.5), p95: at(0.95), withGpu: +(t.total / timed).toFixed(2) };
    result["frameMs"] = frameMs;
    console.log(`frame time (${label}, ${timed} frames after tick ${frames}): median ${frameMs.median} ms, p95 ${frameMs.p95} ms, ${frameMs.withGpu} ms each with the GPU's work (the frames and one capture)`);
  }
  const shots = await tab.eval<Array<{ png: string; width: number; height: number; tick: number } | null>>("globalThis.__og_shots__");
  for (const [i, s] of SHOTS.entries()) {
    const shot = shots[i];
    if (!shot?.png) throw new Error(`${s.name}: the capture answered ${JSON.stringify(shot)?.slice(0, 200)}`);
    const bytes = Uint8Array.from(atob(shot.png), (c) => c.charCodeAt(0));
    const file = join(dir, `${s.name}.png`);
    writeFileSync(file, bytes);
    const row: Record<string, unknown> = { tick: shot.tick, size: `${shot.width}x${shot.height}` };
    (result["shots"] as Record<string, unknown>)[s.name] = row;
    const problem = shot.width !== WIDTH || shot.height !== HEIGHT ? `captured ${shot.width}x${shot.height}, not ${WIDTH}x${HEIGHT}` : blankFrame(decodePng(bytes));
    if (problem) {
      failures++;
      row["error"] = problem;
    }
    console.log(`${problem ? `FAIL ${s.name} (${label}, tick ${shot.tick}): ${problem}` : `ok   ${s.name} (${label}, tick ${shot.tick})`}: ${file}`);
  }
  // What stopped the engine, if anything did (a trap, a panic, a failing system, an uncaught error).
  const stopped = await tab.eval<unknown>("__og_shell__.error");
  if (stopped) throw new Error(`the engine stopped: ${JSON.stringify(stopped)}`);
  // The engine's own log: the Worker's console says its WebGPU device's
  // validation errors and its loss as errors (src/web/worker/device.ts).
  const engine = await tab.eval<string[]>("globalThis.__og_log__ ?? []");
  result["engine"] = engine.slice(-40);
  const errors = [...engine.filter((l) => l.startsWith("error:")), ...log.filter((l) => l.startsWith("exception:"))];
  if (errors.length > 0) throw new Error(`${errors.length} error(s) in the Worker's console or the page:\n${errors.slice(0, 5).join("\n")}`);
} catch (e) {
  failures++;
  // The engine's own log says why a started engine stopped answering.
  const engine = await tab?.eval<string[]>("globalThis.__og_log__ ?? []").catch(() => []) ?? [];
  result["error"] = [String(e instanceof Error ? e.stack : e), ...engine.slice(-20)].join("\n");
  console.log(`FAIL ${result["error"]}`);
} finally {
  await browser.close();
  server.stop();
}
result["ms"] = Math.round(performance.now() - t0);
result["log"] = log.slice(-40);
const report = join(out, `playtest-frames-${label}.json`);
writeFileSync(report, JSON.stringify(result, null, 2) + "\n");
console.log(`${failures === 0 ? "PASS" : "FAIL"} ${project.slice(repo.length + 1)} ${playtestArg} on ${label}: ${SHOTS.length} frame(s) in ${result["ms"]} ms, written to ${dir} to look at; ${report}`);
process.exit(failures === 0 ? 0 : 1);
