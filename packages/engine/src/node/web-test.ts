// og test --host web: the shipped Worker and wasm, replayed in fresh JSC
// and V8 processes. No renderer, browser, native addon or alternate runtime.
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { bundleGame } from "./build.ts";
import { ogBin, readProject } from "./project.ts";
import type { WebReplay } from "./web-headless.ts";

declare const Bun: {
  build(options: { entrypoints: string[]; target: "node"; format: "esm"; outdir: string; naming: string }): Promise<{ success: boolean; logs: unknown[] }>;
};

const args = process.argv.slice(2);
const json = args.includes("--json");
let project = ".", ticks = 600, seed: number | undefined, inputs: string | undefined;
let capture: string | undefined, size = "1280x720", frames = 30;
const commands: { action: string; args: string[] }[] = [];
const here = dirname(fileURLToPath(import.meta.url));
let scratch: string | undefined;
try {
  for (let i = 0; i < args.length; i++) {
    const arg = args[i]!;
    const value = () => {
      const next = args[++i];
      if (!next || next.startsWith("--")) throw new Error(`${arg} needs a value`);
      return next;
    };
    switch (arg) {
      case "--host": if (value() !== "web") throw new Error("--host must be web"); break;
      case "--json": case "--no-check": break;
      case "--ticks": ticks = Number(value()); break;
      case "--seed": seed = Number(value()); break;
      case "--inputs": inputs = value(); break;
      case "--capture": capture = resolve(value()); break;
      case "--size": size = value(); break;
      case "--frames": frames = Number(value()); break;
      case "--setup": { const [action, ...args] = value().split(":"); commands.push({ action: action!, args }); break; }
      default:
        if (arg.startsWith("-")) throw new Error(`unsupported web replay option ${arg}`);
        project = arg;
    }
  }
  if (!Number.isSafeInteger(ticks) || ticks < 1) throw new Error("--ticks must be a positive integer");
  if (seed !== undefined && (!Number.isInteger(seed) || seed < 0 || seed > 0xffffffff)) throw new Error("--seed must be a u32");
  if (!/^\d+x\d+$/.test(size)) throw new Error("--size must be WIDTHxHEIGHT");
  const [width, height] = size.split("x").map(Number) as [number, number];
  if (![width, height].every((n) => Number.isSafeInteger(n) && n > 0)) throw new Error("--size dimensions must be positive integers");
  if (!Number.isSafeInteger(frames) || frames < 1) throw new Error("--frames must be a positive integer");
  const root = resolve(project);
  const command = (argv: string[]) => {
    const result = spawnSync(ogBin(), argv, { encoding: "utf8" });
    if (result.stderr) process.stderr.write(result.stderr);
    if (result.status !== 0) throw new Error(result.error?.message ?? result.stdout);
    if (result.stdout) process.stderr.write(result.stdout);
  };
  if (!args.includes("--no-check")) command(["check", root]);
  command(["cook", root]);
  const checked = readProject(root);
  if (!checked?.input.entry) throw new Error("no project entry");
  scratch = mkdtempSync(join(tmpdir(), "og-web-test-"));
  const bundle = join(scratch, "game.mjs");
  const built = await bundleGame(join(root, checked.input.entry), bundle, "web");
  if (!built.ok) throw new Error(JSON.stringify(built));
  // Bundle the transport adapter too: both engines execute identical JS,
  // rather than depending on either host's TypeScript stripping semantics.
  const adapter = await Bun.build({ entrypoints: [join(here, "web-headless.ts")], target: "node", format: "esm", outdir: scratch, naming: "runner.mjs" });
  if (!adapter.success) throw new Error(JSON.stringify(adapter.logs));
  const url = (path: string) => pathToFileURL(path).href;
  let webgpu: string | undefined;
  if (capture) {
    try { webgpu = url(createRequire(url(join(root, "package.json"))).resolve("webgpu")); }
    catch { throw new Error("Dawn capture needs webgpu: install webgpu@0.6.2 as a dev dependency in the project on the GPU host"); }
  }
  const replay: WebReplay = {
    bundle, ticks, commands,
    ...(capture ? { capture: { webgpu: webgpu!, warmupFrames: frames, shots: [{ tick: ticks, file: capture }] } } : {}),
    ...(inputs ? { inputs: JSON.parse(readFileSync(resolve(inputs), "utf8")) as NonNullable<WebReplay["inputs"]> } : {}),
    start: {
      glue: url(resolve(here, "../../dist/web/origin-engine.js")),
      wasm: url(resolve(here, "../../dist/web/origin-engine_bg.wasm")),
      // The browser bundle has no node:fs branch. Carry the transcoder's
      // bytes over its ordinary URL transport, not its unbundled file reader.
      basis: { js: url(resolve(here, "../../vendor/basis/basis_transcoder.js")), wasm: `data:application/wasm;base64,${readFileSync(resolve(here, "../../vendor/basis/basis_transcoder.wasm"), "base64")}` },
      root: url(root), project: checked.startup, locale: "en",
      ...(capture ? { offscreen: { width, height }, viewport: { width, height, dpr: 1, safeArea: { top: 0, right: 0, bottom: 0, left: 0 } } } : {}),
      ...(seed === undefined ? {} : { seed }),
    },
  };
  const replayFile = join(scratch, "replay.json");
  writeFileSync(replayFile, JSON.stringify(replay));
  const results = (capture ? ["node"] : ["bun", "node"]).map((runtime) => {
    const result = spawnSync(runtime, [join(scratch!, "runner.mjs"), replayFile], { encoding: "utf8", timeout: 120_000, maxBuffer: 32 * 1024 * 1024 });
    if (result.stderr) process.stderr.write(result.stderr);
    if (result.status !== 0) throw new Error(`${runtime} exited with ${result.signal ?? result.status}: ${result.error?.message ?? result.stdout}`);
    return JSON.parse(result.stdout.trim().split("\n").pop()!) as { host: "web"; jsEngine: string; hashes: string[]; gpu?: unknown };
  });
  if (results.some((result) => result.hashes.length !== ticks + 1)) throw new Error("incomplete web replay");
  const firstDivergentTick = capture ? -1 : results[0]!.hashes.findIndex((hash, tick) => hash !== results[1]!.hashes[tick]);
  const ok = firstDivergentTick === -1;
  const report = {
    event: "test", host: "web", ok, ticks, ticksCompared: capture ? 0 : ticks + 1,
    ...(capture ? { renderer: "Dawn", gpu: results[0]!.gpu, capture, framesChecked: 1 } : {}),
    firstDivergentTick: ok ? null : firstDivergentTick,
    engines: results.map(({ jsEngine, hashes }) => ({ jsEngine, hash: hashes.at(-1), hashAtLoad: hashes[0], ...(ok ? {} : { divergentHash: hashes[firstDivergentTick] }) })),
  };
  if (json) console.log(JSON.stringify(report));
  else if (capture) console.log(`web capture: ${capture} (Node/V8, Dawn; frame quality needs review)`);
  else console.log(`web replay ${ok ? "passed" : `diverged at tick ${firstDivergentTick}`}: ${ticks} ticks, JavaScriptCore (Bun) vs V8 (Node)`);
  process.exitCode = ok ? 0 : 1;
} catch (error) {
  const reason = error instanceof Error ? error.message : String(error);
  if (json) console.log(JSON.stringify({ event: "test", host: "web", ok: false, reason }));
  else console.error(`og test --host web: ${reason}`);
  process.exitCode = 1;
} finally {
  if (scratch) rmSync(scratch, { recursive: true, force: true });
}
