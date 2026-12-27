// The two hosts are one engine: the design's hello world (10,000 entities,
// one Move system) gives the same world hash after 600 ticks on the native
// addon and on the wasm module. Each host runs in its own process.
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { expect, test } from "bun:test";
import { dirname, join } from "node:path";
import { tmpdir } from "node:os";
import { ENGINE_BUILD } from "../src/build-identity.ts";
import { bundleGame } from "../src/node/build.ts";
import { DETERMINISM_DOMAINS, tsMathDigest } from "../src/node/determinism.ts";
import type { WebReplay } from "../src/node/web-headless.ts";
import { cookProject, ogBin } from "./support/og-bin.ts";
import { webBuildReason } from "./support/web-build.ts";

// Compare compiled identities, not an environment flag or only ABI names.
const STALE_WASM = (await webBuildReason()) !== null;
// A landing's gate builds no lanes module (OG_WASM_VARIANTS=dev): dist/web-publish
// holds one after scripts/release-wasm.sh and packages/engine/scripts/build.sh.
const NO_LANES_WASM = (await webBuildReason("web-publish")) !== null;

declare const Bun: {
  spawnSync(cmd: string[], o: { cwd: string; env?: Record<string, string | undefined> }): { exitCode: number; stdout: Uint8Array; stderr: Uint8Array };
  spawn(cmd: string[], o: { cwd: string; stdout: "pipe"; stderr: "pipe" }): { exited: Promise<number>; stdout: ReadableStream<Uint8Array>; stderr: ReadableStream<Uint8Array> };
};

const pkg = join(dirname(fileURLToPath(import.meta.url)), "..");

// Unlike cross-host comparisons, this contract also holds for a stale build.
test.skipIf(!existsSync(join(pkg, "dist/web/origin-engine.js")) || !existsSync(join(pkg, "dist/web/origin-engine_bg.wasm")))("the wasm build identity is available before binding its ABI", () => {
  const source = `
    import { readFileSync } from "node:fs";
    import * as module from ${JSON.stringify(join(pkg, "dist/web/origin-engine.js"))};
    await module.default({ module_or_path: readFileSync("./dist/web/origin-engine_bg.wasm") });
    console.log(module.og_runtime_probe_get_engine_build(0));
  `;
  const result = Bun.spawnSync(["bun", "-e", source], { cwd: pkg });
  expect(result.exitCode).toBe(0);
  const identity = new TextDecoder().decode(result.stdout).trim();
  expect(identity).toMatch(/^[0-9a-f]{64}$/);
  expect(identity).not.toBe("0".repeat(64));
});

test.skipIf(STALE_WASM)("the web host refuses a different build before binding its ABI", () => {
  const source = `
    import { readFileSync } from "node:fs";
    import * as module from ${JSON.stringify(join(pkg, "dist/web/origin-engine.js"))};
    import { loadWebHost } from "./src/web/host.ts";
    const glue = { ...module, og_runtime_probe_get_engine_build: () => "0".repeat(64) };
    try { await loadWebHost(glue, readFileSync("./dist/web/origin-engine_bg.wasm")); }
    catch (e) { console.error(e.message); process.exitCode = 1; }
  `;
  const result = Bun.spawnSync(["bun", "-e", source], { cwd: pkg });
  const stderr = new TextDecoder().decode(result.stderr);
  expect(result.exitCode).not.toBe(0);
  expect(stderr).toContain("built from other engine sources than this engine package");
  expect(stderr).toContain("0".repeat(64));
  expect(stderr).toContain("scripts/check.sh full --only web-ready");
  expect(stderr).not.toContain("binding symbols");
}, 120_000);

test("native runtime and JSX bundling refuse a different og build before invoking the addon", () => {
  const expected = "0".repeat(64);
  for (const [entry, symbol, call] of [["index", "loadNativeHost", "loadNativeHost()"], ["build", "compileJsx", 'compileJsx("Hud.tsx", "export const Hud = () => <Text>Hello</Text>")']]) {
    const source = `import { ${symbol} } from "./src/node/${entry}.ts"; try { ${call}; } catch (e) { console.error(e.message); process.exitCode = 1; }`;
    const result = Bun.spawnSync(["bun", "-e", source], {
      cwd: pkg,
      env: { ...process.env, OG_ENGINE_BUILD: expected },
    });
    const stderr = new TextDecoder().decode(result.stderr);
    expect(result.exitCode).not.toBe(0);
    expect(stderr).toContain("built from other engine sources than this og");
    expect(stderr).toContain(expected);
    expect(stderr).toContain("packages/engine/scripts/build.sh --native");
    expect(stderr).not.toContain("DataView");
  }
});

test.skipIf(STALE_WASM)("a scripted game replays deterministic math identically in JavaScriptCore and V8", () => {
  const fixture = join(pkg, "tests/fixtures/js-math");
  const result = Bun.spawnSync([ogBin(), "test", fixture, "--host", "web", "--ticks", "120", "--inputs", join(fixture, "inputs.json"), "--json", "--no-check"], { cwd: pkg });
  const stdout = new TextDecoder().decode(result.stdout);
  if (result.exitCode !== 0) throw new Error(new TextDecoder().decode(result.stderr) + stdout);
  const report = JSON.parse(stdout.trim().split("\n").at(-1)!);
  expect(report.host).toBe("web");
  expect(report.ok).toBe(true);
  expect(report.ticksCompared).toBe(121);
  expect(report.firstDivergentTick).toBeNull();
  expect(report.engines.map((engine: { jsEngine: string }) => engine.jsEngine)).toEqual(["JavaScriptCore", "V8"]);
  expect(report.engines[0].hash).toMatch(/^[0-9a-f]{16}$/);
  expect(report.engines[0].hash).toBe(report.engines[1].hash);
  expect(report.engines[0].hash).not.toBe(report.engines[0].hashAtLoad);
}, 120_000);

test.skipIf(STALE_WASM)("web replay delivers time-zero input after initialization through the native command path", async () => {
  const scratch = mkdtempSync(join(tmpdir(), "og-web-input-"));
  const fixture = join(pkg, "tests/fixtures/js-math/src/main.ts");
  const run = (args: string[]) => {
    const result = Bun.spawnSync(args, { cwd: pkg });
    if (result.exitCode !== 0) throw new Error(new TextDecoder().decode(result.stderr) + new TextDecoder().decode(result.stdout));
    return JSON.parse(new TextDecoder().decode(result.stdout).trim().split("\n").at(-1)!);
  };
  try {
    const bundle = join(scratch, "game.mjs");
    const built = await bundleGame(fixture, bundle, "web");
    expect(built.ok).toBe(true);
    const adapter = Bun.spawnSync(["bun", "build", join(pkg, "src/node/web-headless.ts"), "--target=node", `--outfile=${join(scratch, "runner.mjs")}`], { cwd: pkg });
    if (adapter.exitCode !== 0) throw new Error(new TextDecoder().decode(adapter.stderr));
    for (const source of ["command", "input", "startup"] as const) {
      const key = source === "startup" ? "KeyX" : "KeyY";
      const commands = source === "startup" ? [] : [{ action: "enter_playing", args: [key] }];
      if (source === "command") commands.push({ action: "key_down", args: [`Shift+${key}`] });
      const inputs: NonNullable<WebReplay["inputs"]> = [
        ...(source === "command" ? [] : [{ tick: 0, event: { kind: "key", key, action: "down" } } as const]),
        { tick: 1, event: { kind: "key", key, action: "up" } },
      ];
      const replay: WebReplay = {
        bundle, ticks: 3, commands, inputs,
        start: {
          glue: pathToFileURL(join(pkg, "dist/web/origin-engine.js")).href,
          wasm: pathToFileURL(join(pkg, "dist/web/origin-engine_bg.wasm")).href,
        },
      };
      const file = join(scratch, "replay.json");
      writeFileSync(file, JSON.stringify(replay));
      const native = run(["bun", "-e", `
        import { loadNativeHost } from "./src/node/index.ts";
        import { createEngine } from "./src/runtime.ts";
        loadNativeHost();
        const game = (await import(${JSON.stringify(fixture)})).default;
        const must = r => { if (!r.ok) throw new Error(r.reason); return r.value; };
        const e = must(createEngine(game));
        must(await e.prepare());
        const commands = ${JSON.stringify(commands)};
        if (commands.length) {
          const script = commands.map(c => [c.action, ...c.args].join(":")).join(";");
          if (!e.probe.commands(script)) throw new Error("script refused");
          must(e.frame(0));
        }
        const hashes = [e.hash()];
        const offsets = [];
        for (let tick = 0; tick < 3; tick++) {
          for (const input of ${JSON.stringify(inputs)}) if (input.tick === tick && !e.probe.input(input.event)) throw new Error("input refused");
          must(e.advance(1));
          hashes.push(e.hash());
          offsets.push(e.probe.get("MathResults.offset"));
        }
        console.log(JSON.stringify({ hashes, offsets }));
      `]);
      // Equality alone could let both hosts lose the event. It must change
      // the game's resource on the very first tick, once, not a later tick.
      expect(native.offsets).toEqual(Array(3).fill({ ok: true, value: 0.1 }));
      for (const runtime of ["bun", "node"]) {
        const web = run([runtime, join(scratch, "runner.mjs"), file]);
        expect(web.hashes).toEqual(native.hashes);
      }
    }
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}, 120_000);

test.skipIf(STALE_WASM)("development digests agree across hosts and native lanes actually execute in parallel", async () => {
  const run = async (host: string, lanes: string) => {
    const result = Bun.spawn(["env", `OG_LANES=${lanes}`, "bun", "tests/support/determinism.ts", host], { cwd: pkg, stdout: "pipe", stderr: "pipe" });
    const [stdout, stderr, code] = await Promise.all([new Response(result.stdout).text(), new Response(result.stderr).text(), result.exited]);
    if (code !== 0) throw new Error(stderr);
    const value = JSON.parse(stdout.trim().split("\n").pop()!);
    expect(Object.keys(value.digests).sort()).toEqual([...DETERMINISM_DOMAINS]);
    for (const digest of Object.values(value.digests)) expect(digest).toMatch(/^[0-9a-f]{16}$/);
    return value;
  };
  // These isolated worlds are independent; do not sum three long scenarios
  // into one deadline while the full gate is compiling beside them.
  const [serial, parallel, web] = await Promise.all([run("node", "off"), run("node", "4"), run("web", "off")]);
  expect(parallel.digests).toEqual(serial.digests);
  expect(web.digests).toEqual(serial.digests);
  expect(serial.parallelCalls).toBe(0);
  expect(parallel.parallelCalls).toBeGreaterThan(0);

  // Verify the 11th domain (`tsMath`: 50,000-round sincos + sinCos64) matches across JSC (Bun) and V8 (Node).
  const scratch = mkdtempSync(join(tmpdir(), "og-ts-math-"));
  try {
    const built = Bun.spawnSync(["bun", "build", join(pkg, "src/node/determinism.ts"), "--target=node", `--outfile=${join(scratch, "determinism.mjs")}`], { cwd: pkg });
    expect(built.exitCode).toBe(0);
    const v8 = Bun.spawnSync(["node", join(scratch, "determinism.mjs"), "--print"], { cwd: pkg });
    expect(v8.exitCode).toBe(0);
    const v8Digests = JSON.parse(new TextDecoder().decode(v8.stdout).trim().split("\n").pop()!);
    const jscDigests = tsMathDigest();
    expect(v8Digests).toEqual(jscDigests);
    expect(v8Digests.tsMath).toBe(serial.digests.tsMath);
    expect(v8Digests.sinCos64).toBe(serial.sinCos64Ref);
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}, 180_000);

function hello(host: string, ...extra: string[]): { engineBuild: string; tick: number; hash: string; hashAtLoad: string; entities: number } {
  const r = Bun.spawnSync(["bun", "tests/support/hello-hash.ts", "--host", host, ...extra], { cwd: pkg });
  const out = new TextDecoder().decode(r.stdout);
  if (r.exitCode !== 0) throw new Error(`${host} host: ${new TextDecoder().decode(r.stderr)}${out}`);
  return JSON.parse(out.trim().split("\n").pop()!);
}

test.skipIf(STALE_WASM)("the native and the web host agree on the world hash after 600 ticks", () => {
  const node = hello("node");
  const web = hello("web");
  // Shells and build metadata ship this value; both compiled hosts must
  // expose the same identity for saves and probe handshakes to agree.
  expect(node.engineBuild).toBe(ENGINE_BUILD);
  expect(web.engineBuild).toBe(ENGINE_BUILD);
  expect(node.tick).toBe(600);
  expect(node.entities).toBe(10000);
  expect(web.hash).toBe(node.hash);
  // The hash measures the simulation: it moved from load, and a different
  // seed (other spawn positions) gives another world.
  expect(node.hash).not.toBe(node.hashAtLoad);
  expect(hello("node", "--seed", "7").hash).not.toBe(node.hash);
}, 240_000);

function physics(host: string, ...extra: string[]) {
  const env = host === "node" && extra.includes("--threads")
    ? { ...process.env, OG_LANES: extra[extra.indexOf("--threads") + 1] }
    : process.env;
  const r = Bun.spawnSync(["bun", "tests/support/physics-hash.ts", "--host", host, ...extra], { cwd: pkg, env });
  const out = new TextDecoder().decode(r.stdout);
  if (r.exitCode !== 0) throw new Error(`${host} host: ${new TextDecoder().decode(r.stderr)}${out}`);
  return JSON.parse(out.trim().split("\n").pop()!) as {
    tick: number; hash: string; hashAtLoad: string; body63: { y: number } | null; tally: { entered: number; started: number; contacts: number; inside: number } | null;
    wheels: { value: number; broken: boolean }[];
    touching: { force: number }[];
    samples?: ReturnType<typeof import("./support/physics-interactions.ts").sampleInteractions> & { hashes: string[]; landing: number[] };
    snapshot?: string; refused?: string; restored?: { tick: number; hash: string };
    lanes?: { threads: number; pool: string; parallelCalls: number; sites: Record<string, { calls: number }> };
    modules?: string[];
  };
}

for (const profile of ["3d", "2d"]) {
  test.skipIf(STALE_WASM)(`a ${profile} physics scene gives the same world hash on both hosts after 600 ticks`, () => {
    const node = physics("node", "--profile", profile);
    const web = physics("web", "--profile", profile);
    expect(node.tick).toBe(600);
    expect(web.hash).toBe(node.hash);
    expect(web.body63).toEqual(node.body63);
    expect(web.tally).toEqual(node.tally);
    expect(web.wheels).toEqual(node.wheels);
    // What lies on the floor and how hard, to the bit and in one order.
    expect(web.touching).toEqual(node.touching);
    expect(node.touching.filter((t) => t.force > 0).length).toBeGreaterThan(10);
    // The drive broke; what it drove was turning.
    expect(node.wheels.map((w) => w.broken)).toEqual([true, false, false]);
    expect(Math.abs(node.wheels[2]!.value)).toBeGreaterThan(0);
    // The simulation ran: bodies fell and settled above the floor, the
    // collision and sensor events reached a system, and bodies stayed in the sensor.
    expect(node.hash).not.toBe(node.hashAtLoad);
    expect(node.body63!.y).toBeGreaterThan(0);
    expect(node.body63!.y).toBeLessThan(6);
    expect(node.tally!.started).toBeGreaterThan(0);
    expect(node.tally!.contacts).toBeGreaterThan(0);
    expect(node.tally!.entered).toBeGreaterThan(0);
    expect(node.tally!.inside).toBeGreaterThan(node.tally!.entered);
  }, 180_000);
}

// The module a cross-origin isolated page runs: wasm atomics, its lanes on
// Workers. It has no world dump, so the worlds are compared by their
// snapshots, which every host writes alike. The bodies are enough for the
// step to go to the pool (og-physics's `pool_bodies` for four Workers).
for (const [profile, bodies] of [["3d", "512"], ["2d", "1024"]] as const) {
  test.skipIf(STALE_WASM)(`${profile} flexible contacts, controls, wading and pending voxel edits survive restore across hosts`, () => {
    if (profile === "3d") cookProject("tests/fixtures/lane-panic", pkg);
    const scene = ["--profile", profile, "--bodies", bodies, "--ticks", "60", "--snapshot", "--interactions"];
    const node = physics("node", ...scene, "--threads", "off");
    expect(node.tick).toBe(60);
    const sample = node.samples!;
    expect(sample.upper).toBeGreaterThan(0.8);
    expect(sample.ghost).toBeLessThan(-1.5);
    expect(sample.fabric).toBeGreaterThan(0);
    expect(sample.drape).toBeGreaterThan(-0.5);
    expect(sample.hashes.length).toBe(60);
    for (const y of sample.landing) expect(y).toBeGreaterThan(0);
    expect(sample.drops[0]).toBeGreaterThan(0);
    expect(sample.belt.slice(0, 3).every(p => p.y < -1)).toBe(true);
    expect(sample.belt[3]!.x).toBeGreaterThan(263.2);
    expect(sample.belt[3]!.y).toBeGreaterThan(0);
    expect(sample.motion?.fraction).toBeCloseTo(0.468, 2);
    expect(sample.ray?.featureKind).toBe(3);
    expect(sample.pid).not.toBeNull();
    expect(sample.mass?.inertia.z).toBeCloseTo(800, 2);
    expect(sample.wheels.some(w => w.position.y - 0.4 < sample.pool!.height && w.angularVelocity !== 0)).toBe(true);
    expect(sample.ground?.surfaceTag).toBe(7);
    if (profile === "3d") {
      const low = Math.min(...sample.garment.map(p => p.y));
      expect(low).toBeGreaterThan(0);
      expect(low).toBeLessThan(0.2);
    }
    const compare = (other: ReturnType<typeof physics>) => {
      expect(other.samples).toEqual(sample);
      expect(other.snapshot === node.snapshot).toBe(true);
    };
    compare(physics("node", ...scene, "--threads", "4"));
    compare(physics("web", ...scene));
    if (!NO_LANES_WASM) {
      compare(physics("lanes", ...scene));
      for (const threads of [2, 4]) {
        const pooled = physics("lanes", ...scene, "--threads", String(threads));
        expect(pooled.lanes!.threads).toBe(threads);
        expect(pooled.lanes!.sites.physics!.calls).toBeGreaterThan(0);
        compare(pooled);
      }
    }
  }, 240_000);

  test.skipIf(NO_LANES_WASM)(`a ${profile} physics scene ends in the same world in the lanes module, on Workers and alone, as natively`, () => {
    const scene = ["--profile", profile, "--bodies", bodies, "--ticks", "240", "--snapshot"];
    const node = physics("node", ...scene);
    const alone = physics("lanes", ...scene);
    const pooled = physics("lanes", ...scene, "--threads", "4");
    expect(node.tick).toBe(240);
    expect(node.hash).not.toBe(node.hashAtLoad);
    expect(alone.lanes!.parallelCalls).toBe(0);
    expect(pooled.lanes!.threads).toBe(4);
    expect(pooled.lanes!.sites.physics!.calls).toBeGreaterThan(0);
    // Not toBe on the text: a megabyte of diff says nothing.
    expect(alone.snapshot === node.snapshot).toBe(true);
    expect(pooled.snapshot === node.snapshot).toBe(true);
  }, 240_000);
}

test.skipIf(STALE_WASM)("every web module is built with SIMD, which a flag that replaces another drops in silence", () => {
  const files = ["web/origin-engine_bg.wasm", ...(NO_LANES_WASM ? [] : ["web-publish/origin-engine_bg.wasm", "web-publish/origin-engine-lanes_bg.wasm"])];
  for (const file of files) {
    const module = new WebAssembly.Module(new Uint8Array(readFileSync(join(pkg, "dist", file))));
    const [features] = WebAssembly.Module.customSections(module, "target_features");
    expect(new TextDecoder("latin1").decode(features), file).toContain("simd128");
  }
});
