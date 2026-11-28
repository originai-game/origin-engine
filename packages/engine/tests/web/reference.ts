// The browser reference tiers of the effect and overlay frames:
// the former test sample's five stations (every E1 effect, each under the
// screen-space HUD and og.ui badge the overlay pass draws) rendered in
// headless Chrome on WebGPU (the engine's only web tier) at
// 1280×720, DPR 1, from the dev web export's engine Worker, and compared
// with the former test sample (`webgpu`) when
// that frame is committed there, else with the recording tier's (`RECORDING`,
// png.ts; Metal's for a project whose references predate the move to the GPU
// host), under og-tests' rule
// (crates/og-tests/src/compare.rs `tolerance_for`, png.ts `toleranceFor`):
// a channel off by more than 32/255 is an outlier; against this tier's own
// frame fail above 0.5 % outliers or an RGB RMSE above 0.01, against another
// tier's above the cross-platform tolerance.
//
// The page (reference.page.ts) starts the export's game.js with no gate and
// no clock; the harness drives it as `og run --commands` drives the native
// host, one `frame` of one tick and one render at a time, so TAA, motion
// blur and particles see every frame the native references saw. The
// stations are the playtest's (tests/frames.og.ts): the same `station:`
// commands at the same seconds, each frame captured at its screenshot's tick.
// First the Worker gets `call("probe", "commands", {…})` with an object and
// must answer the probe's refusal (it once trapped the wasm), then runs them.
//
//   bun tests/web/reference.ts [--record] [--out <dir>] [--chrome <path>]
//   make web-reference                        the lane
//
// Another project's playtest frames: --project <dir> (relative to the
// repository) with --script "<og run --commands script>" and
// --shots name@tick,... (the ticks its screenshots run at); the script runs
// as it is and each shot is compared with <dir>/references/<tier>/<name>.png
// (each shot falls back to the recording tier's on its own). --playtest <file> (relative
// to the project) takes the script and shots from a frames playtest instead,
// as reference-ui.ts does the kit's: its commands without screenshots, `quit`,
// `expect:frame` and `dump_*`, each `<t>:screenshot:<file>` a shot at tick round(60 t), its
// size the canvas's; one process (a playtest with `then`, `room` or `seed`
// is refused). --print prints the script and shots it would run and exits,
// with no cook, export or Chrome. --size WxH drives another
// canvas size (default 1280x720, still DPR 1), --references <dir> (relative
// to the repository) reads and records the references somewhere else, and
// --sheet <name>.png,<factor>,<cols> compares each shot, box-filtered by
// <factor>, with its cell of the sheet <name>.png (shots in order, <cols>
// cells a row; --record composes and writes the sheet): og-ui's kit in
// reference-ui.ts.
//
// --looks runs the former test sample's looks station instead of its five
// stations: tests/looks-script.ts's commands (the playtest's, without its
// screenshots and quit) in one run, one shot per preset of the catalogue at
// its screenshot's tick (37), each compared with references/<tier>/
// looks-<slug>.png, else the recording tier's; its output defaults to
// dist/test-reference/looks.
//
// --time <n> then drives n more frames after the last shot and reports the
// wall time of each `frame` call (one tick, one render submitted: median and
// p95) and of the n frames plus one capture, whose readback waits for the
// GPU to finish them (the frame time with the GPU's work, amortised), in
// reference-<tier>.json's `frameMs`.
//
// --record writes the frames as references/<tier>/ instead of comparing.
// --tier compat makes the renderer for its compatibility tier (og-render
// Tier::Compat, compatibility mode's limits and ceiling) on whatever adapter
// the browser gives, judged against the same references.
// Writes <out>/<tier>/<station>.png, <station>.diff.rgba on a mismatch (raw
// RGBA, differences x4, outliers red) and reference-<tier>.json (default
// dist/test-reference/out; on an error, with the engine's last log lines).
// Exits 1 when a station does not match or has no reference (neither its
// tier's nor the recording tier's), the engine does not start or the probe does not
// refuse. Needs Chrome (cdp.ts: a missing one is an error), or Firefox with
// --firefox [<path>] (bidi.ts; WebGPU opens a window), or Chrome on an Android
// phone with --android [<serial>] (cdp.ts Browser.android; its tier is
// webgpu-android, judged against webgpu-android, else webgpu, else the recording tier, a
// webgpu-android frame recorded only for a legitimate difference:
// the former test sample or Safari with --safari (webdriver.ts; its
// tier is webgpu-safari, judged the same way: the former test sample

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { settingsOf, webBuild } from "../../src/node/web-build.ts";
import { bundleGame } from "../../src/node/build.ts";
import { readProject } from "../../src/node/project.ts";
import { adapterName } from "../../src/web/webgpu.ts";
import { recordReference } from "../../src/playtest.ts";
import { collectPlaytests } from "../../src/node/playtest-files.ts";
import { androidOf, Browser, chromePath } from "./cdp.ts";
import { Firefox, firefoxPath } from "./bidi.ts";
import { Safari, safariDriverPath } from "./webdriver.ts";
import { serve } from "./serve.ts";
import { cookProject } from "../support/og-bin.ts";
import { compareFrames as compare, CROSS_TOLERANCE, decodePng, RECORDING, TOLERANCE, toleranceFor, type Image } from "../support/png.ts";
import { encodePngBest } from "../../src/node/png.ts";

declare const Bun: {
  build(o: { entrypoints: string[]; target: string; format: string }): Promise<{ success: boolean; logs: unknown[]; outputs: Array<{ text(): Promise<string> }> }>;
  spawnSync(cmd: string[], o?: { cwd?: string; stdout?: string; stderr?: string }): { exitCode: number; stderr: Uint8Array };
};

const args = process.argv.slice(2);
const opt = (name: string) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);
const here = dirname(fileURLToPath(import.meta.url));
const pkg = join(here, "..", "..");
const repo = join(pkg, "..", "..");
const project = join(repo, opt("--project") ?? "tests/fixtures/vehicle-terrain");
const android = androidOf(args);
const safari = args.includes("--safari") ? safariDriverPath(args) : undefined;
const tier = android ? "webgpu-android" : safari ? "webgpu-safari" : "webgpu";
const record = args.includes("--record");
const work = join(pkg, "dist", "test-reference");
const out = resolve(opt("--out") ?? join(work, "out"));
const TICK_RATE = 60;

/**
 * --playtest <file>: the script and shots are the playtest's own (as
 * reference-ui.ts takes the kit's), so a retimed playtest moves its browser
 * frames with it: its setup at tick 0, its commands without screenshots, `quit` and `dump_*`,
 * and each `<t>:screenshot:<file>` a shot at tick round(60 t).
 */
const playtestFile = opt("--playtest") ?? (!opt("--script") && !opt("--shots") ? "tests/drive.og.ts" : undefined);
const fromPlaytest = playtestFile
  ? await (async () => {
      const file = resolve(project, playtestFile);
      // The file's one runPlaytest call: its script, collected without playing it.
      const descs = await collectPlaytests(file, project);
      if (descs.length !== 1) throw new Error(`${file} plays ${descs.length} scripts: the reference page takes a playtest file with one runPlaytest call`);
      const desc = descs[0]!;
      // One fresh process on the game's own seed: what the page runs.
      for (const k of ["then", "room", "seed"] as const) if (desc[k] !== undefined) throw new Error(`${opt("--playtest")} sets ${k}: the reference page runs one process of the game's own seed`);
      if (opt("--script") || opt("--shots")) throw new Error("--playtest takes its script and shots from the playtest: pass neither --script nor --shots");
      // Its setup (what a host does before the first tick) first, at tick 0.
      const script: string[] = (desc.setup ?? "").split(";").filter(Boolean).map((s) => `0:${s}`);
      const shots: string[] = [];
      for (const step of desc.commands.split(";")) {
        const [at, action, ...rest] = step.split(":");
        if (action === "screenshot") shots.push(`${rest[0]!.replace(/\.png$/, "")}@${Math.round(Number(at) * TICK_RATE)}`);
        // A frame expectation is this script's own shot comparison, against this tier's reference.
        else if (action !== "quit" && !action!.startsWith("dump_") && !(action === "expect" && rest[0] === "frame")) script.push(step);
      }
      return { script: script.join(";"), shots: shots.join(","), size: desc.size };
    })()
  : undefined;
const [WIDTH, HEIGHT] = (opt("--size") ?? fromPlaytest?.size ?? "1280x720").split("x").map(Number) as [number, number];
if (!(WIDTH > 0 && HEIGHT > 0)) throw new Error(`--size ${opt("--size")}: write WIDTHxHEIGHT`);
const refsRoot = opt("--references") ? join(repo, opt("--references")!) : join(project, "references");
/** --sheet: the sheet's file, the box filter, the cells a row. */
const SHEET = opt("--sheet")
  ? (([name, factor, cols]) => ({ name: name!, factor: Number(factor), cols: Number(cols) }))(opt("--sheet")!.split(","))
  : undefined;

/** The playtest's stations (tests/frames.og.ts): switched at `at` seconds, captured at tick `tick`, the tick its `screenshot` runs at. */
const SHOTS = fromPlaytest?.shots ?? opt("--shots");
if (!SHOTS) throw new Error("provide --playtest or --shots");
const STATIONS: ReadonlyArray<{ name: string; at: number; tick: number }> = SHOTS.split(",").map((s) => {
      const [name, tick] = s.split("@");
      return { name: name!.replace(/\.png$/, ""), at: 0, tick: Number(tick) };
    });
const SCRIPT = fromPlaytest?.script ?? opt("--script") ?? "";
if (args.includes("--print")) {
  console.log(JSON.stringify({ project: project.slice(repo.length + 1), size: `${WIDTH}x${HEIGHT}`, script: SCRIPT, shots: STATIONS.map((s) => `${s.name}@${s.tick}`) }, null, 1));
  process.exit(0);
}
const firefox = args.includes("--firefox") ? firefoxPath(args) : undefined;
const chrome = firefox || android || safari ? "" : chromePath(args);

/** An n× box filter, rounded (templates/ui-kit/tests/styles.ts `shrink`). */
function shrink(img: Image, n: number): Image {
  const w = Math.floor(img.width / n);
  const h = Math.floor(img.height / n);
  const out = new Uint8Array(w * h * 4);
  const area = n * n;
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      for (let k = 0; k < 4; k++) {
        let sum = 0;
        for (let dy = 0; dy < n; dy++) for (let dx = 0; dx < n; dx++) sum += img.rgba[((n * y + dy) * img.width + n * x + dx) * 4 + k]!;
        out[(y * w + x) * 4 + k] = Math.floor((sum + (area >> 1)) / area);
      }
    }
  }
  return { width: w, height: h, rgba: out };
}

/** Copies `cell` (`cw`×`ch`) into or out of cell `i` of a sheet of `cols` columns. */
function blit(sheet: Image, cell: Image, i: number, cols: number, into: boolean): void {
  const x0 = (i % cols) * cell.width;
  const y0 = Math.floor(i / cols) * cell.height;
  for (let y = 0; y < cell.height; y++) {
    const at = ((y0 + y) * sheet.width + x0) * 4;
    if (into) sheet.rgba.set(cell.rgba.subarray(y * cell.width * 4, (y + 1) * cell.width * 4), at);
    else cell.rgba.set(sheet.rgba.subarray(at, at + cell.width * 4), y * cell.width * 4);
  }
}

cookProject(project, repo);
const dist = join(work, basename(project));
const built = await webBuild(project, join(project, "src", "main.ts"), dist, false, settingsOf(project));
if (!built.ok) throw new Error(built.reason);

const page = await Bun.build({ entrypoints: [join(here, "reference.page.ts")], target: "browser", format: "esm" });
if (!page.success) throw new Error(page.logs.map(String).join("\n"));
writeFileSync(join(dist, "reference-page.js"), await page.outputs[0]!.text());
const html = `<!doctype html><html><head><meta charset="utf-8"><title>reference</title>
<style>html,body{margin:0;background:#14161b}canvas{display:block;width:${WIDTH}px;height:${HEIGHT}px}</style></head>
<body><canvas></canvas><script type="module" src="/game/reference-page.js"></script></body></html>`;
const server = serve({ dist, isolate: true, extra: { "/reference.html": html } });
const browser = firefox
  ? await Firefox.launch({ firefox, headless: false })
  : safari
    ? await Safari.launch({ driver: safari, width: WIDTH, height: HEIGHT })
    : await Browser.from(args, { chrome, width: WIDTH, height: HEIGHT, reverse: [server.port] });
const log: string[] = [];
const dir = join(out, tier);
mkdirSync(dir, { recursive: true });
const own = join(refsRoot, tier);
// The recording tier's set (compare.rs `RECORDING_TIER`), else Metal's for a
// project whose frames were recorded before the set moved to the GPU host.
const recorded = join(refsRoot, existsSync(join(refsRoot, RECORDING)) ? RECORDING : "metal");
/** The reference a shot (or the sheet) is judged against: this tier's, else webgpu's (a phone's or Safari's tier), else the recording tier's. */
const referenceOf = (file: string) =>
  record || existsSync(join(own, file))
    ? join(own, file)
    : tier !== "webgpu" && existsSync(join(refsRoot, "webgpu", file))
      ? join(refsRoot, "webgpu", file)
      : join(recorded, file);
const result: Record<string, unknown> = { tier, size: `${WIDTH}x${HEIGHT}`, tolerance: TOLERANCE, crossTolerance: CROSS_TOLERANCE, script: SCRIPT, stations: {} as Record<string, unknown> };
if (browser instanceof Browser && browser.device) result["device"] = browser.device;
if (SHEET) result["sheet"] = { ...SHEET, against: referenceOf(SHEET.name).slice(repo.length + 1) };
const sheetRef = SHEET && !record && existsSync(referenceOf(SHEET.name)) ? decodePng(new Uint8Array(readFileSync(referenceOf(SHEET.name)))) : undefined;
const cells: Image[] = [];
let failures = 0;
const t0 = performance.now();
let tab: Awaited<ReturnType<typeof browser.open>> | undefined;
try {
  tab = await browser.open("about:blank", log);
  await tab.send("Emulation.setDeviceMetricsOverride", { width: WIDTH, height: HEIGHT, deviceScaleFactor: 1, mobile: false });
  await tab.send("Page.navigate", { url: `http://127.0.0.1:${server.port}/reference.html?project=${encodeURIComponent(JSON.stringify(readProject(project)?.startup ?? {}))}${opt("--tier") === "compat" ? "&tier=compat" : ""}` });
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
  // error (it used to trap the wasm), and the same Worker runs the stations.
  const refused = await tab.eval<string>(`__og_shell__.call("probe", "commands", { script: ${JSON.stringify(SCRIPT)} }).then((v) => "answered " + JSON.stringify(v), (e) => String(e && e.message || e))`);
  if (refused !== "probe.commands: script must be a string, not object") throw new Error(`commands with an object: ${refused}`);
  result["refused"] = refused;
  const scheduled = await tab.eval<{ scheduled?: number } | null>(`__og_shell__.call("probe", "commands", ${JSON.stringify(SCRIPT)})`);
  if (!scheduled?.scheduled) throw new Error(`the station script was not scheduled: ${JSON.stringify(scheduled)}`);
  // One tick and one rendered frame per call, as og run does natively, so
  // TAA, motion blur and particles see every frame the native references saw.
  const frames = await tab.eval<number>(`(async () => {
    const shell = globalThis.__og_shell__;
    const ticks = ${JSON.stringify(STATIONS.map((s) => s.tick))};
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
      // not landed yet, ask again (docs/web-export.md); the clock is held,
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
  // The engine's own log (wgpu's validation errors land there).
  result["engine"] = (await tab.eval<string[]>("globalThis.__og_log__ ?? []")).slice(-40);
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
    console.log(`frame time (${tier}, ${timed} frames after tick ${frames}): median ${frameMs.median} ms, p95 ${frameMs.p95} ms, ${frameMs.withGpu} ms each with the GPU's work (the frames and one capture)`);
  }
  const shots = await tab.eval<Array<{ png: string; width: number; height: number; tick: number } | null>>("globalThis.__og_shots__");
  if (sheetRef && SHEET) {
    const need = `${SHEET.cols * Math.floor(WIDTH / SHEET.factor)}x${Math.ceil(STATIONS.length / SHEET.cols) * Math.floor(HEIGHT / SHEET.factor)}`;
    if (`${sheetRef.width}x${sheetRef.height}` !== need) throw new Error(`${referenceOf(SHEET.name)} is ${sheetRef.width}x${sheetRef.height}, not ${need} (one cell for each of the ${STATIONS.length} shots)`);
  }
  for (const [i, s] of STATIONS.entries()) {
    const shot = shots[i];
    if (!shot?.png) throw new Error(`${s.name}: the capture answered ${JSON.stringify(shot)?.slice(0, 200)}`);
    const bytes = Uint8Array.from(atob(shot.png), (c) => c.charCodeAt(0));
    const file = join(dir, `${s.name}.png`);
    writeFileSync(file, bytes);
    const row: Record<string, unknown> = { tick: shot.tick, size: `${shot.width}x${shot.height}` };
    (result["stations"] as Record<string, unknown>)[s.name] = row;
    if (shot.width !== WIDTH || shot.height !== HEIGHT) {
      failures++;
      row["error"] = `captured ${shot.width}x${shot.height}, not ${WIDTH}x${HEIGHT}`;
      console.log(`FAIL ${s.name}: ${row["error"]}`);
      continue;
    }
    if (SHEET) {
      // The shot as its cell: compared with the sheet's cell, or kept for the sheet --record writes.
      const c = shrink(decodePng(bytes), SHEET.factor);
      cells.push(c);
      if (record) continue;
      if (!sheetRef) throw new Error(`no sheet at ${referenceOf(SHEET.name)}; record it with --record`);
      const want: Image = { width: c.width, height: c.height, rgba: new Uint8Array(c.width * c.height * 4) };
      blit(sheetRef, want, i, SHEET.cols, false);
      const limit = toleranceFor(tier, referenceOf(SHEET.name));
      const d = compare(c, want, limit);
      const ok = d.ok;
      Object.assign(row, { cell: i, outliers: +(d.outliers * 100).toFixed(3), rmse: +d.rmse.toFixed(5), ok });
      if (!ok) {
        failures++;
        writeFileSync(join(dir, `${s.name}.diff.rgba`), d.diff);
      }
      console.log(`${ok ? "ok  " : "FAIL"} ${s.name} (${tier}, tick ${shot.tick}): cell ${i} of ${SHEET.name}: ${(d.outliers * 100).toFixed(3)} % outliers (≤ ${limit.outliers * 100} %), RMSE ${d.rmse.toFixed(5)} (≤ ${limit.rmse}) against ${referenceOf(SHEET.name).slice(repo.length + 1)}`);
      continue;
    }
    if (record) {
      recordReference(file, join(own, `${s.name}.png`));
      console.log(`recorded ${join(own, `${s.name}.png`)} (tick ${shot.tick})`);
      continue;
    }
    const against = referenceOf(`${s.name}.png`);
    row["against"] = against.slice(repo.length + 1);
    if (!existsSync(against)) {
      failures++;
      row["error"] = `no reference at ${join(own, `${s.name}.png`).slice(repo.length + 1)} or ${against.slice(repo.length + 1)}; record one with --record`;
      console.log(`FAIL ${s.name} (${tier}): ${row["error"]}`);
      continue;
    }
    const limit = toleranceFor(tier, against);
    const d = compare(decodePng(bytes), decodePng(new Uint8Array(readFileSync(against))), limit);
    const ok = d.ok;
    Object.assign(row, { outliers: +(d.outliers * 100).toFixed(3), rmse: +d.rmse.toFixed(5), ok });
    if (!ok) {
      failures++;
      // magick -size 1280x720 -depth 8 rgba:<station>.diff.rgba diff.png
      writeFileSync(join(dir, `${s.name}.diff.rgba`), d.diff);
    }
    console.log(`${ok ? "ok  " : "FAIL"} ${s.name} (${tier}, tick ${shot.tick}): ${(d.outliers * 100).toFixed(3)} % outliers (≤ ${limit.outliers * 100} %), RMSE ${d.rmse.toFixed(5)} (≤ ${limit.rmse}) against ${against.slice(repo.length + 1)}`);
  }
  if (SHEET && record) {
    const cw = cells[0]!.width;
    const ch = cells[0]!.height;
    const sheet: Image = { width: SHEET.cols * cw, height: Math.ceil(cells.length / SHEET.cols) * ch, rgba: new Uint8Array(0) };
    sheet.rgba = new Uint8Array(sheet.width * sheet.height * 4);
    cells.forEach((c, i) => blit(sheet, c, i, SHEET.cols, true));
    mkdirSync(own, { recursive: true });
    writeFileSync(join(own, SHEET.name), encodePngBest(sheet));
    console.log(`recorded ${join(own, SHEET.name)} (${cells.length} cells)`);
  }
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
writeFileSync(join(out, `reference-${tier}.json`), JSON.stringify(result, null, 2) + "\n");
console.log(`${failures === 0 ? "PASS" : "FAIL"} ${tier} references: ${STATIONS.length} stations in ${result["ms"]} ms; ${join(out, `reference-${tier}.json`)}`);
process.exit(failures === 0 ? 0 : 1);
