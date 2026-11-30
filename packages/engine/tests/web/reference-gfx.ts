// og-tests' shared gfx scenes compiled to wasm32, with their assets, on
// WebGPU in a browser or Node/Dawn. Each draws the native harness's frames
// and update-before-render order, then reads the offscreen target back.
// Browser tiers fall back to webgpu then the Vulkan recording reference;
// Dawn requires its own references/webgpu-dawn frame. Moved frames are
// reported for visual review, never scored as a landing failure. Missing,
// blank, wrong-size and GPU-validation-error frames fail on every host.
//
//   bun tests/web/reference-gfx.ts [--build-only | --prebuilt] [--record] [--scene a,b | --check-scatter | --check-taau] [--time <frames>] [--cpu-culling] [--cull-dump] [--bisect <spec;spec>] [--perf-out <dir>] [--out <dir>] [--chrome <path> | --firefox [<path>] | --safari]
//   node tests/web/reference-gfx.ts --dawn [the same scene, record and timing options]
// --dawn runs the same wasm scene functions directly under Node/V8 and Dawn,
// without a page or browser; references/webgpu-dawn sits beside Vulkan.
//
// First, every supported WGSL module (og_gfx_shader_sources) goes through
// the device's own compiler; one it refuses fails the run. Unsupported
// capabilities are reported as skipped, never validated on a weaker device.
// A scene with no reference on the tier (scenes::Applies) is listed as
// not applying, not rendered.
// --record writes the frames as references/<tier>/ instead of comparing.
// --time <n> then times the scenes og-tests' perf suite times natively
// (crates/og-tests/tests/perf.rs): after the capture, 7 runs of n frames,
// each run ending in a capture whose readback waits for the GPU to finish
// them; the best run per frame lands in
// crates/og-tests/perf/<tier>-chrome-<adapter>/<scene>.json beside the
// native baselines, with the median wall time of one render call (the CPU
// cost of encoding and submitting a frame) and the last frame's counts.
// The perf-only city scenes (CITY: city-street, city-aerial) and crowds (CROWDS:
// crowd-2k to crowd-50k, og-render's GPU-driven crowd path) are timed only
// when --scene names them, as is any scene --scene names (with --time),
// the shadows-aa cost scenes (COSTS) among them. --cpu-culling culls on the CPU on WebGPU too
// (og-render's Culling::Cpu); --bisect "<spec>;<spec>" draws each
// cut-down of each scene with GPU and with CPU culling and compares the two
// (og-tests-web og_gfx_bisect has the knobs), instead of the references;
// --cull-dump writes <scene>.cull.json beside
// each frame: the GPU cull's buffers after it (args and scan whole, the
// others hashed per 4 KiB; og-tests-web og_gfx_cull_buffer, dev builds
// only), for comparing one frame's cull between two browsers
// (the former test sample --perf-out writes the
// timing JSON to <dir>/<tier>[-cpu-culling]/ instead (evidence runs).
// Writes <out>/<tier>/<scene>.png, <scene>.diff.png on a mismatch and
// reference-gfx-<tier>.json (default dist/test-gfx/out). Moved frames are
// reported for review; missing, wrongly sized or blank frames fail, as in
// the native suite. Needs Chrome (cdp.ts) or, with
// --firefox, Firefox (bidi.ts), or with --safari, Safari (webdriver.ts; judged
// as webgpu-safari, falling back to webgpu, then the recording tier),
// wasm-bindgen at the Cargo.lock version and the wasm32 target.

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { spawnSync } from "node:child_process";
import { androidOf, Browser, chromePath } from "./cdp.ts";
import { Firefox, firefoxPath } from "./bidi.ts";
import { Safari, safariDriverPath } from "./webdriver.ts";
import { serve } from "./serve.ts";
import { decodePng, encodePng, encodePngBest, type Image } from "../../src/node/png.ts";
import { adapterName } from "../../src/web/webgpu.ts";
import { compareFrames as compare, frameProblem, RECORDING, TOLERANCE, type Tolerance as Limit } from "../support/png.ts";
import { buildGfxWasm } from "../support/gfx-build.ts";
import { installDawn } from "../../src/node/web-headless.ts";
import { createRequire } from "node:module";

const { cpus, loadavg } = createRequire(import.meta.url)("node:os") as { cpus(): { model: string }[]; loadavg(): number[] };

declare function atob(data: string): string;

const args = process.argv.slice(2);
const opt = (name: string) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);
const here = dirname(fileURLToPath(import.meta.url));
const pkg = join(here, "..", "..");
const repo = join(pkg, "..", "..");
const android = androidOf(args);
const safari = args.includes("--safari") ? safariDriverPath(args) : undefined;
// A phone's frames (webgpu-android) and Safari's (webgpu-safari) are their own
// reference tier, falling back to the browsers' webgpu and then the recording tier; recorded
// only for a legitimate implementation difference (the former test sample
const dawn = args.includes("--dawn");
if (dawn && ("Bun" in globalThis || android || safari || args.includes("--firefox"))) throw new Error("--dawn runs under Node, without a browser: node tests/web/reference-gfx.ts --dawn");
const tier = dawn ? "webgpu-dawn" : android ? "webgpu-android" : safari ? "webgpu-safari" : "webgpu";
const record = args.includes("--record");
const work = join(pkg, "dist", "test-gfx");
const out = resolve(opt("--out") ?? join(work, "out"));
const firefox = args.includes("--firefox") ? firefoxPath(args) : undefined;
const chrome = dawn || firefox || android || safari ? "" : chromePath(args);
const refs = join(repo, "crates", "og-tests", "references");
/** Where a scene's references live. */
function referencesOf(scene: string): { root: string; name: string } {
  return { root: refs, name: scene };
}
/** The scenes crates/og-tests/tests/perf.rs times natively. */
// The scenes crates/og-tests/tests/perf.rs times natively (tilemap-256 is
// built for timing only, not in scenes::SCENES), timed the same way: 7 runs.
const PERF = ["gltf-reference", "spheres-20k", "point-spot-lights", "showcase", "sprites-20k", "lights-256", "tilemap-256"];
const RUNS = 7;
/** Perf-only scenes (scenes::build, not SCENES), timed when --scene names them. */
const CITY = ["city-street", "city-aerial"];
/** Perf-only crowds (scenes::build, not SCENES), timed when --scene names them. */
const CROWDS = ["crowd-2k", "crowd-5k", "crowd-20k", "crowd-50k"];
/** The shadows-aa round's cost scenes (scenes::build only): each forced point shadow
 * storage, PCSS on and off, FXAA and TAA's refinements against their plain frames. */
const COSTS = [
  "point-shadows-cube", "shadows-local-8-cube", "shadows-local-8-paraboloid",
  "shadows-soft-off", "aa-off", "taa-motion",
];
const cpuCulling = args.includes("--cpu-culling");
const cullDump = args.includes("--cull-dump");
const checkShaders = args.includes("--check-shaders");
const checkScatter = args.includes("--check-scatter");
const checkTaau = args.includes("--check-taau");
const checksOnly = checkShaders || checkScatter || checkTaau;
const perfOut = opt("--perf-out");

function run(cmd: string[], env = process.env): string {
  const r = spawnSync(cmd[0]!, cmd.slice(1), { cwd: repo, env, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
  if (r.status !== 0) throw new Error(`${cmd.join(" ")}: ${r.error?.message ?? r.stderr.slice(-4000)}`);
  return r.stdout;
}

// --build-only builds the module and its page (dist/test-gfx/site) and stops; --prebuilt serves
// the one there without building, on a host with no Rust (the final L4 pass's bundle carries it).
// Functional frames use wasm-test; timings and recorded references use perf.
// Then wasm-bindgen for the browser. Its own
// target dir: og-tests-web unifies og-render's features differently from the
// gate's wasm-build, and cargo keeps one fingerprint per unit whatever its
// features, so sharing target/wasm32-unknown-unknown would rebuild og-render
// for both every time (scripts/check.sh wasm_build).
const t0 = performance.now();
const dist = join(work, "site");
if (!args.includes("--prebuilt")) {
  const targetDir = join(process.env.CARGO_TARGET_DIR ? resolve(repo, process.env.CARGO_TARGET_DIR) : join(repo, "target"), "wasm-gfx");
  const profile = record || opt("--time") || perfOut || process.env.OG_PERF === "1" ? "perf" : "wasm-test";
  const raw = buildGfxWasm(run, targetDir, profile);
  const lock = /name = "wasm-bindgen"\nversion = "([^"]+)"/.exec(readFileSync(join(repo, "Cargo.lock"), "utf8"))?.[1];
  const have = run(["wasm-bindgen", "--version"]).trim().split(" ")[1];
  if (lock !== have) throw new Error(`wasm-bindgen ${have} does not match Cargo.lock ${lock} (scripts/install-tools.sh)`);
  run(["wasm-bindgen", "--target", "web", "--out-dir", join(dist, "pkg"), "--out-name", "og-tests", raw]);
} else if (!existsSync(join(dist, "pkg", "og-tests.js"))) {
  throw new Error(`--prebuilt: no ${join(dist, "pkg", "og-tests.js")} (bun tests/web/reference-gfx.ts --build-only)`);
}
const buildMs = Math.round(performance.now() - t0);
if (args.includes("--build-only")) {
  console.log(`og-tests gfx module built in ${buildMs} ms: ${dist}`);
  process.exit(0);
}

const html = `<!doctype html><html><head><meta charset="utf-8"><title>og-tests gfx</title></head><body>
<script type="module">
import init, * as gfx from "/game/pkg/og-tests.js";
try { await init(); globalThis.__gfx = gfx; } catch (e) { globalThis.__gfx_error = String(e && e.stack || e); }
</script></body></html>`;
const server = dawn ? null : serve({ dist, isolate: false, extra: { "/gfx.html": html } });
const gpu = dawn ? await installDawn(pathToFileURL(createRequire(import.meta.url).resolve("webgpu")).href) : null;
const browser = dawn ? null : firefox
  ? await Firefox.launch({ firefox, headless: false })
  : safari
    ? await Safari.launch({ driver: safari, width: 1280, height: 720 })
    : await Browser.from(args, { chrome, width: 1280, height: 720, reverse: [server!.port] });
/** The phone a --android run draws on (model and serial), else null. */
const device = browser instanceof Browser ? browser.device : null;
const log: string[] = [];
const dir = join(out, tier);
mkdirSync(dir, { recursive: true });

type Opened = { tier: string; adapter: string; software: boolean; antialias: string; frames: number; width: number; height: number; tolerance: Limit; cross: Limit };
/** og_tests::compare::tolerance_for: the scene's tolerance against its own tier's reference (or on a software adapter), its cross-platform one against another tier's. */
const limitFor = (o: Opened, reference: string): Limit => (basename(dirname(reference)) === tier || o.software ? o.tolerance : o.cross);


const slug = (s: string) => s.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
const result: Record<string, unknown> = { tier, buildMs, scenes: {} as Record<string, unknown> };
const rows = result["scenes"] as Record<string, Record<string, unknown>>;
let failures = 0;
const t1 = performance.now();
// A scene that panics inside the module (a wgpu validation error, say)
// leaves its promise unsettled and the module unusable: a scene fails at
// the page's first uncaught exception after it started, or after SCENE_MS,
// and after a failure the next scene starts on a fresh page.
const SCENE_MS = 120_000;
function bounded<T>(p: Promise<T>, what: string): Promise<T> {
  const from = log.length;
  let timer: ReturnType<typeof setInterval> | undefined;
  const t0 = performance.now();
  const late = new Promise<never>((_, reject) => {
    timer = setInterval(() => {
      if (log.slice(from).some((l) => l.startsWith("exception:"))) reject(new Error(`${what} threw in the page`));
      else if (performance.now() - t0 > SCENE_MS) reject(new Error(`${what} did not finish in ${SCENE_MS / 1000} s`));
    }, 100);
  });
  return Promise.race([p, late]).finally(() => clearInterval(timer));
}
let dawnInstances = 0;
async function page() {
  if (dawn) {
    // A wasm panic poisons its instance. Like a new browser page, a new
    // module URL gives a failed scene's successor a fresh wasm instance.
    const gfx = await import(`${pathToFileURL(join(dist, "pkg", "og-tests.js")).href}?instance=${dawnInstances++}`);
    await gfx.default({ module_or_path: readFileSync(join(dist, "pkg", "og-tests_bg.wasm")) });
    Object.assign(globalThis, { __gfx: gfx });
    if (cpuCulling) gfx.og_gfx_cpu_culling(true);
    return { async eval<T = unknown>(source: string): Promise<T> { return await (0, eval)(source); } };
  }
  const t = await browser!.open(`http://127.0.0.1:${server!.port}/gfx.html`, log);
  await t.until("globalThis.__gfx || globalThis.__gfx_error", 60_000);
  const failed = await t.eval<string | undefined>("globalThis.__gfx_error");
  if (failed) throw new Error(`the module did not load: ${failed}`);
  if (cpuCulling) await t.eval("globalThis.__gfx.og_gfx_cpu_culling(true)");
  return t;
}
try {
  let tab = await page();
  // Every WGSL module the renderer compiles, through the browser's compiler (Tint): naga, which the
  // gate validates them with natively, misses part of WGSL's uniformity rules, and a module the
  // browser refuses invalidates every frame that uses it. Not with --scene: a run of chosen scenes.
  if ((!opt("--scene") && !checksOnly) || checkShaders) {
    const shaders = await tab.eval<{ checked: number; skipped: { label: string; missing: string[] }[]; refused: { label: string; messages: string[] }[] }>(`(async () => {
      // Match the player's adapter options; a cold NVIDIA GPU process can also answer null initially.
      const deadline = performance.now() + 30_000;
      let adapter;
      do {
        let timer;
        try {
          adapter = await Promise.race([
            navigator.gpu.requestAdapter({ powerPreference: "high-performance", featureLevel: "compatibility" }),
            new Promise((_, reject) => { timer = setTimeout(() => reject(new Error("the browser found no WebGPU adapter after 30000 ms")), Math.max(0, deadline - performance.now())); }),
          ]);
        } finally { clearTimeout(timer); }
        if (!adapter) await new Promise((resolve) => setTimeout(resolve, 100));
      } while (!adapter && performance.now() < deadline);
      if (!adapter) throw new Error("the browser found no WebGPU adapter after 30000 ms");
      const requiredFeatures = ["subgroups", "shader-f16"].filter(f => adapter.features.has(f));
      const requiredLimits = {};
      for (const name of ["maxSampledTexturesPerShaderStage", "maxStorageBuffersPerShaderStage", "maxStorageBuffersInVertexStage"]) {
        if (adapter.limits[name] !== undefined) requiredLimits[name] = adapter.limits[name];
      }
      const device = await adapter.requestDevice({ requiredFeatures, requiredLimits });
      // ShaderSource.needs is the renderer's capability contract, not a
      // label/extension guess. WebGPU never grants native binding arrays.
      const caps = new Set();
      if (device.features.has("subgroups")) caps.add("subgroup");
      if (device.features.has("shader-f16")) caps.add("shaderF16");
      if (device.limits.maxStorageBuffersInVertexStage > 0 ||
          device.limits.maxStorageBuffersInVertexStage === undefined) caps.add("vertexStorage");
      if (device.limits.maxSampledTexturesPerShaderStage >= 24 &&
          device.limits.maxStorageBuffersPerShaderStage >= 8) caps.add("highBindingSlots");
      const refused = [], skipped = [];
      let checked = 0;
      for (const s of JSON.parse(globalThis.__gfx.og_gfx_shader_sources())) {
        const missing = s.needs.filter(cap => !caps.has(cap));
        if (missing.length) { skipped.push({ label: s.label, missing }); continue; }
        const info = await device.createShaderModule({ label: s.label, code: s.wgsl }).getCompilationInfo();
        const errors = info.messages.filter((m) => m.type === "error").map((m) => m.lineNum + ":" + m.linePos + ": " + m.message);
        checked++;
        if (errors.length) refused.push({ label: s.label, messages: errors });
      }
      device.destroy();
      return { checked, skipped, refused, features: [...device.features], caps: [...caps] };
    })()`);
    result["shaders"] = shaders;
    for (const s of shaders.skipped) console.log(`skip shader ${s.label} (${tier}): device lacks ${s.missing.join(", ")}`);
    if (shaders.refused.length > 0) {
      failures++;
      for (const r of shaders.refused) console.error(`FAIL shader ${r.label} (${tier}): ${r.messages.slice(0, 3).join("; ")}`);
    } else console.log(`ok   ${shaders.checked} supported shader modules compile (${tier}); ${shaders.skipped.length} skipped`);
  }
  // A correct indirect count does not prove the copies reached the draw:
  // the browser's scatter scan once left holes in its compacted list.
  // --check-scatter runs this contract alone, without reference frames.
  if ((!opt("--scene") && !checksOnly) || checkScatter) {
    const check = await bounded(tab.eval<{ copies?: number; error?: string }>(`globalThis.__gfx.og_gfx_check_scatter().then(copies => ({ copies }), e => ({ error: String(e) }))`), "scatter coverage");
    result["scatter"] = check;
    if (check.error) throw new Error(check.error);
    console.log(`ok   scatter draws all ${check.copies} visible copies (${tier})`);
  }
  // An integer-pixel camera pan must carry thin foreground history even
  // when the nearest low-resolution sample falls on the background.
  // --check-taau runs the contract without reading reference frames.
  if ((!opt("--scene") && !checksOnly) || checkTaau) {
    const check = await bounded(tab.eval<{ samples?: number; error?: string }>(`globalThis.__gfx.og_gfx_check_taau_motion().then(samples => ({ samples }), e => ({ error: String(e) }))`), "TAAU motion");
    result["taau"] = check;
    if (check.error) throw new Error(check.error);
    console.log(`ok   TAAU preserves all ${check.samples} foreground/background samples (${tier})`);
  }
  const all = await tab.eval<string[]>("__gfx.og_gfx_scenes()");
  const only = opt("--scene")?.split(",");
  const timed = Number(opt("--time") ?? 0);
  const retained = all.filter((scene) => {
    const { root, name } = referencesOf(scene);
    return existsSync(join(root, RECORDING, `${name}.png`));
  });
  const scenes = checksOnly ? [] : only ?? (timed > 0 ? [...retained, ...PERF.filter((p) => !retained.includes(p))] : retained);
  if (scenes.length === 0 && !checksOnly) throw new Error("no retained GPU reference scenes");
  for (const s of scenes) if (!all.includes(s) && !PERF.includes(s) && !CITY.includes(s) && !CROWDS.includes(s) && !COSTS.includes(s)) throw new Error(`no scene ${s} (og-tests knows ${all.join(", ")})`);
  // --bisect "a;b;...": each cut-down (og-tests-web og_gfx_bisect) of each
  // scene drawn with GPU culling and with CPU culling in the same browser,
  // the two frames compared: the first cut-down whose frames agree names
  // what the GPU path's frame needs to go wrong. No reference is read.
  const bisect = opt("--bisect");
  for (const row of bisect ? bisect.split(";") : []) {
    // A row's "dump" knob: read the args back after its GPU frame (as --cull-dump).
    const dump = cullDump || row.split(",").includes("dump");
    const spec = row.split(",").filter((k) => k !== "dump").join(",");
    for (const scene of scenes) {
      const frames: Image[] = [];
      const ms: number[] = [];
      for (const cpu of [false, true]) {
        const shot = await bounded(tab.eval<{ w: number; h: number; rgba: string; ms: number; stats: unknown }>(`(async () => {
          const gfx = globalThis.__gfx;
          gfx.og_gfx_bisect(${JSON.stringify(spec)});
          gfx.og_gfx_cpu_culling(${cpu});
          const o = JSON.parse(await gfx.og_gfx_open(${JSON.stringify(scene)}));
          const t = performance.now();
          const stats = JSON.parse(gfx.og_gfx_render(o.frames));
          const px = await gfx.og_gfx_capture();
          const ms = performance.now() - t;
          stats.passes = JSON.parse(gfx.og_gfx_passes());
          if (${dump} && !${cpu}) {
            const layout = JSON.parse(gfx.og_gfx_cull_layout());
            if (layout) {
              const b = await gfx.og_gfx_cull_buffer("args");
              stats.batches = layout.batches;
              stats.args = Array.from(new Uint32Array(b.buffer, b.byteOffset, b.byteLength >> 2)).slice(0, 40);
              // The instances: region 0 the uploaded records, region 1 the first pass's
              // culled copy (nothing culled: the same records in the same order).
              const ib = await gfx.og_gfx_cull_buffer("instances");
              const w = new Uint32Array(ib.buffer, ib.byteOffset, ib.byteLength >> 2);
              const n = layout.instances, differ = [];
              for (let i = 0; i < n; i++)
                for (let k = 0; k < 16; k++)
                  if (w[i * 16 + k] !== w[(n + i) * 16 + k]) { differ.push(i); break; }
              stats.instancesBytes = ib.byteLength;
              stats.regionDiffer = { count: differ.length, first: differ.slice(0, 8) };
              stats.record0 = Array.from(new Float32Array(ib.buffer, ib.byteOffset, 16));
              stats.region1record0 = Array.from(new Float32Array(ib.buffer, ib.byteOffset + n * 64, 16));
            }
          }
          gfx.og_gfx_close();
          let bin = "";
          for (let i = 0; i < px.length; i += 0x8000) bin += String.fromCharCode.apply(null, px.subarray(i, i + 0x8000));
          return { w: o.width, h: o.height, rgba: btoa(bin), ms, stats };
        })()`), `${scene} [${spec}]`);
        const img: Image = { width: shot.w, height: shot.h, rgba: Uint8Array.from(atob(shot.rgba), (c) => c.charCodeAt(0)) };
        frames.push(img);
        ms.push(Math.round(shot.ms));
        writeFileSync(join(dir, `${scene}.bisect-${spec.replace(/[^a-z0-9]+/gi, "_") || "none"}-${cpu ? "cpu" : "gpu"}.png`), encodePng(img));
        if (!cpu) console.log(`     ${scene} [${row}] GPU culling: ${JSON.stringify(shot.stats)}`);
      }
      const d = compare(frames[0]!, frames[1]!, TOLERANCE);
      const same = d.ok;
      (result["bisect"] as Record<string, unknown> | undefined) ?? (result["bisect"] = {});
      (result["bisect"] as Record<string, unknown>)[`${scene} [${row}]`] = { outliers: +(d.outliers * 100).toFixed(3), rmse: +d.rmse.toFixed(5), gpuMs: ms[0], cpuMs: ms[1], same };
      console.log(`${same ? "same" : "DIFF"} ${scene} [${row}]: GPU against CPU culling ${(d.outliers * 100).toFixed(3)} % outliers, RMSE ${d.rmse.toFixed(5)}; ${ms[0]} ms against ${ms[1]} ms`);
    }
  }
  if (bisect) scenes.length = 0;
  for (const scene of scenes) {
    const row: Record<string, unknown> = {};
    rows[scene] = row;
    const ts = performance.now();
    const seen = log.length;
    try {
      // Open, draw the scene's frames, read the last one back (base64 RGBA).
      const shot = await bounded(tab.eval<{ opened: Opened; rgba?: string; renderMs?: number; cull?: unknown }>(`(async () => {
        const gfx = globalThis.__gfx;
        const opened = JSON.parse(await gfx.og_gfx_open(${JSON.stringify(scene)}));
        const t = performance.now();
        gfx.og_gfx_render(opened.frames);
        const px = await gfx.og_gfx_capture();
        const renderMs = performance.now() - t;
        let bin = "";
        for (let i = 0; i < px.length; i += 0x8000) bin += String.fromCharCode.apply(null, px.subarray(i, i + 0x8000));
        // --cull-dump: the GPU cull's buffers after the frame, args and scan
        // whole, the rest as an FNV-1a hash per 4 KiB (a dev-only readback).
        let cull = null;
        if (${cullDump}) {
          const layout = JSON.parse(gfx.og_gfx_cull_layout());
          if (layout) {
            cull = { ...layout, words: {}, hashes: {} };
            for (const { name } of layout.buffers) {
              const b = await gfx.og_gfx_cull_buffer(name);
              const w = new Uint32Array(b.buffer, b.byteOffset, b.byteLength >> 2);
              if (name === "args" || name === "scan") cull.words[name] = Array.from(w);
              else {
                const h = [];
                for (let i = 0; i < w.length; i += 1024) {
                  let x = 0x811c9dc5;
                  for (let j = i; j < Math.min(i + 1024, w.length); j++) x = Math.imul(x ^ w[j], 16777619) >>> 0;
                  h.push(x);
                }
                cull.hashes[name] = h;
              }
            }
          }
        }
        return { opened, rgba: btoa(bin), renderMs, cull };
      })()`), scene);
      if (cullDump) writeFileSync(join(dir, `${scene}.cull.json`), JSON.stringify(shot.cull) + "\n");
      const o = shot.opened;
      const adapterInfo = await tab
        .eval<Parameters<typeof adapterName>[0]>(
          `navigator.gpu.requestAdapter({ powerPreference: "high-performance", featureLevel: "compatibility" }).then((a) => a && a.info && { vendor: a.info.vendor, architecture: a.info.architecture, isFallbackAdapter: a.info.isFallbackAdapter }).catch(() => null)`,
        )
        .catch(() => null);
      const namedAdapter = adapterName(adapterInfo, o.software);
      Object.assign(row, { tier: o.tier, adapter: namedAdapter, software: o.software, antialias: o.antialias, frames: o.frames });
      result["adapter"] ??= namedAdapter;
      result["software"] ??= o.software;
      // The renderer's tier is webgpu in every browser; a phone's or Safari's is only a reference tier.
      if (o.tier !== "webgpu") throw new Error(`rendered on ${o.tier}, not webgpu`);
      if (dawn && (record || timed > 0) && !/nvidia.*l4/i.test(`${gpu?.adapter?.vendor} ${gpu?.adapter?.device} ${gpu?.adapter?.description}`)) throw new Error("Dawn reference recording and timings require an NVIDIA L4");
      row["renderMs"] = +shot.renderMs!.toFixed(1);
      const img: Image = { width: o.width, height: o.height, rgba: Uint8Array.from(atob(shot.rgba!), (c) => c.charCodeAt(0)) };
      const png = encodePng(img);
      const file = join(dir, `${scene}.png`);
      mkdirSync(dirname(file), { recursive: true });
      writeFileSync(file, png);
      const where = referencesOf(scene);
      const recorded = join(where.root, RECORDING, `${where.name}.png`);
      if (existsSync(recorded)) {
        const reference = decodePng(new Uint8Array(readFileSync(recorded)));
        const problem = frameProblem(img, reference);
        if (problem) throw new Error(problem);
        const ml = limitFor(o, recorded);
        const m = compare(img, reference, ml);
        row[RECORDING] = { moved: !m.ok };
      }
      if (!all.includes(scene) || (timed > 0 && !retained.includes(scene))) {
        console.log(`--   ${scene} (${tier}): timed only (no retained reference)`);
      } else if (record) {
        mkdirSync(join(where.root, tier), { recursive: true });
        const to = join(where.root, tier, `${where.name}.png`);
        writeFileSync(to, encodePngBest(img));
        console.log(`rec  ${scene} (${tier}) -> ${to.slice(repo.length + 1)}`);
      } else {
        const own = join(where.root, tier, `${where.name}.png`);
        // A phone's or Safari's tier falls back to the browsers' webgpu, then the recording tier.
        const browsers = join(where.root, "webgpu", `${where.name}.png`);
        const against = dawn || existsSync(own) ? own : tier !== "webgpu" && existsSync(browsers) ? browsers : recorded;
        if (!existsSync(against)) throw new Error(`no reference at ${own} or ${recorded}; record one with --record --scene ${scene}`);
        const limit = limitFor(o, against);
        const reference = decodePng(new Uint8Array(readFileSync(against)));
        const problem = frameProblem(img, reference);
        if (problem) throw new Error(problem);
        const d = compare(img, reference, limit);
        const ok = d.ok;
        Object.assign(row, { against: against.slice(repo.length + 1), moved: !ok, ok: true });
        if (!ok) {
          writeFileSync(join(dir, `${scene}.diff.png`), encodePng({ width: img.width, height: img.height, rgba: d.diff }));
        }
        console.log(`${ok ? "ok   " : "moved"} ${scene} (${tier}) against ${against.slice(repo.length + 1)}${ok ? "" : "; review the actual frame"}`);
      }
      if (timed > 0 && (PERF.includes(scene) || CITY.includes(scene) || (only?.includes(scene) ?? false))) {
        const t = await bounded(tab.eval<{ runs: number[]; each: number[]; stats: Record<string, unknown> }>(`(async () => {
          const gfx = globalThis.__gfx;
          const runs = [], each = [];
          let stats = "{}";
          gfx.og_gfx_render(10);
          await gfx.og_gfx_capture();
          for (let r = 0; r < ${RUNS}; r++) {
            const start = performance.now();
            for (let i = 0; i < ${timed}; i++) {
              const t = performance.now();
              stats = gfx.og_gfx_render(1);
              each.push(performance.now() - t);
            }
            await gfx.og_gfx_capture();
            runs.push((performance.now() - start) / ${timed});
          }
          return { runs, each, stats: JSON.parse(stats) };
        })()`), `timing ${scene}`);
        // wgpu names no web adapter (its description only): vendor and architecture from the
        // adapter the renderer asks for (og-render power_preference), software from the renderer's own.
        const info = await tab.eval<Parameters<typeof adapterName>[0]>(`navigator.gpu.requestAdapter({ powerPreference: "high-performance" }).then((a) => a && a.info && { vendor: a.info.vendor, architecture: a.info.architecture, isFallbackAdapter: a.info.isFallbackAdapter }).catch(() => null)`).catch(() => null);
        const adapter = adapterName(info, o.software);
        const runs = [...t.runs].sort((a, b) => a - b).map((v) => +v.toFixed(3));
        const each = [...t.each].sort((a, b) => a - b);
        const perf = {
          scene,
          tier,
          host: dawn ? "Node/V8 + Dawn" : "browser",
          browser: dawn ? null : firefox ? "Firefox (bidi.ts)" : safari ? "Safari (webdriver.ts)" : device ? `Chrome on ${device} (cdp.ts)` : "Chrome for Testing (cdp.ts)",
          adapter,
          culling: cpuCulling ? "cpu" : "auto",
          last_frame: t.stats,
          width: o.width,
          height: o.height,
          frames_per_run: timed,
          runs_ms: runs,
          frame_ms: runs[0],
          submit_median_ms: +each[Math.floor(each.length / 2)]!.toFixed(3),
          load: loadavg().map((l) => +l.toFixed(1)),
          note: "each run ends in one capture (its readback waits for the GPU to finish the run's frames)",
        };
        // The directory names the machine (its CPU, which on Apple silicon is
        // the GPU's name too), or the phone's model; the adapter stays in the file.
        const pdir = perfOut
          ? join(resolve(perfOut), `${tier}${cpuCulling ? "-cpu-culling" : ""}`)
          : join(repo, "crates", "og-tests", "perf", dawn ? `${tier}-${slug(gpu?.adapter?.device ?? "unknown")}` : `${tier}-${firefox ? "firefox" : safari ? "safari" : "chrome"}-${slug(device?.replace(/ \(.*$/, "") ?? cpus()[0]?.model ?? "") || "unknown"}`);
        mkdirSync(pdir, { recursive: true });
        writeFileSync(join(pdir, `${scene}.json`), JSON.stringify(perf, null, 2) + "\n");
        row["frameMs"] = perf.frame_ms;
        console.log(`time ${scene} (${tier}): ${perf.frame_ms} ms per frame on ${adapter} (best of ${RUNS} x ${timed}), submit median ${perf.submit_median_ms} ms, last frame ${JSON.stringify(t.stats)} -> ${pdir.slice(repo.length + 1)}`);
      }
      await tab.eval("globalThis.__gfx.og_gfx_close()");
    } catch (e) {
      failures++;
      // What the page logged meanwhile names the cause (a panic's message).
      const said = log.slice(seen).filter((l) => l.includes("panicked:")).join("\n");
      row["error"] = String(e instanceof Error ? e.message : e) + (said ? `\n${said}` : "");
      console.log(`FAIL ${scene} (${tier}): ${row["error"]}`);
      tab = await page();
    } finally {
      row["ms"] = Math.round(performance.now() - ts);
    }
  }
} catch (e) {
  failures++;
  result["error"] = String(e instanceof Error ? e.stack : e);
  console.log(`FAIL ${result["error"]}`);
} finally {
  await browser?.close();
  server?.stop();
}
if (gpu) {
  result["host"] = "Node/V8 + Dawn";
  result["gpu"] = gpu.adapter;
  result["validationErrors"] = gpu.errors;
  if (gpu.errors.length) failures++;
}
result["ms"] = Math.round(performance.now() - t1);
result["log"] = log.slice(-40);
writeFileSync(join(out, `reference-gfx-${tier}.json`), JSON.stringify(result, null, 2) + "\n");
const n = Object.keys(rows).length;
console.log(`${failures === 0 ? "PASS" : "FAIL"} og-tests gfx on ${tier}: ${n} scenes in ${result["ms"]} ms (module built in ${buildMs} ms); ${join(out, `reference-gfx-${tier}.json`)}`);
process.exit(failures === 0 ? 0 : 1);
