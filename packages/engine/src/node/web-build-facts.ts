import { appendFileSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { availableParallelism } from "node:os";
import { ENGINE_ROOT } from "./build.ts";
import { HOST_BUILD_ID } from "../build-identity.ts";
import type { SizeRow } from "./web-build-downloads.ts";

declare const Bun: {
  build(o: { entrypoints: string[]; target: string; format: string; minify?: boolean }): Promise<{ success: boolean; logs: unknown[]; outputs: Array<{ text(): Promise<string> }> }>;
  spawnSync(cmd: string[], o?: { stdin?: Uint8Array; stdout?: string; stderr?: string }): { exitCode: number; stdout: Uint8Array; stderr: Uint8Array };
  spawn(cmd: string[], o: { stdin: Uint8Array; stdout: "pipe"; stderr: "ignore" }): { exited: Promise<number>; stdout: ReadableStream<Uint8Array> };
  gzipSync(data: Uint8Array, o?: { level?: number }): Uint8Array;
  which(cmd: string): string | null;
  CryptoHasher: new (algorithm: string) => { update(data: Uint8Array | string): unknown; digest(encoding: "hex" | "base64"): string };
  version: string;
};

const here = dirname(fileURLToPath(import.meta.url));
// Opt-in evidence survives a killed exporter without changing its stdout protocol.
export function buildTrace(event: string, fields: Record<string, unknown> = {}): void {
  const file = process.env.OG_BUILD_TRACE;
  if (!file) return;
  try {
    appendFileSync(file, JSON.stringify({ at: Date.now(), pid: process.pid, event, ...fields }) + "\n");
  } catch {
    // Diagnostics cannot make a build fail.
  }
}
export function walk(dir: string): string[] {
  const out: string[] = [];
  for (const name of readdirSync(dir).sort()) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) out.push(...walk(path));
    else out.push(path);
  }
  return out;
}

/** Subresource Integrity metadata of `data`: `sha384-<base64>`, as the cook writes it (og-cook's `integrity`). */
export function integrityOf(data: Uint8Array | string): string {
  const h = new Bun.CryptoHasher("sha384");
  h.update(data);
  return `sha384-${h.digest("base64")}`;
}

export function sha256(data: Uint8Array | string): string {
  const h = new Bun.CryptoHasher("sha256");
  h.update(data);
  return h.digest("hex");
}

// Facts that depend only on a file's bytes and are slow to recompute (brotli
// -q 11 of an engine module takes a core for a minute or more; the host's
// hello needs a bun process that loads it) are kept by sha256 across builds,
// so a test that builds four times or a `og build` after an edit to game code
// pays for the engine once. They are kept in two places. The engine's own
// modules' are written when it is packed (ENGINE_FACTS, by `--engine-facts`),
// so the first build of a new install does not compute them; an install is
// never written to. Every other fact goes to the user's cache directory
// (factsFile), which keeps its newest 2000 entries.
export const ENGINE_FACTS = join(ENGINE_ROOT, "dist", "build-facts.json");

/**
 * The file builds keep their facts in: `facts.json` in `OG_BUILD_CACHE`, or
 * in `~/.cache/origingame/build` (`%LOCALAPPDATA%\origingame\build`
 * without a home). Null when `OG_BUILD_CACHE` is `off` or empty, or there is
 * no directory to use: the build then recomputes.
 */
export function factsFile(env: Record<string, string | undefined> = process.env): string | null {
  const given = env.OG_BUILD_CACHE;
  if (given !== undefined) return given === "" || given === "off" ? null : join(given, "facts.json");
  if (env.HOME) return join(env.HOME, ".cache", "origingame", "build", "facts.json");
  if (env.LOCALAPPDATA) return join(env.LOCALAPPDATA, "origingame", "build", "facts.json");
  return null;
}

function factsIn(file: string | null): Record<string, unknown> {
  if (!file) return {};
  try {
    return JSON.parse(readFileSync(file, "utf8")) as Record<string, unknown>;
  } catch {
    return {};
  }
}

let shipped: Record<string, unknown> | null = null;
let cache: Record<string, unknown> | null = null;
/** A fact kept by an earlier build or packed with the engine, or undefined. */
export function factGet(key: string): unknown {
  cache ??= factsIn(factsFile());
  if (key in cache) return cache[key];
  shipped ??= factsIn(ENGINE_FACTS);
  return shipped[key];
}
/** Keeps a fact for later builds. A cache that cannot be written is not an error: the next build recomputes. */
export function factPut(key: string, value: unknown): void {
  const file = factsFile();
  // What another build wrote since this one read the file is kept: builds run side by side.
  cache = { ...cache, ...factsIn(file) };
  delete cache[key];
  cache[key] = value;
  const keys = Object.keys(cache);
  for (const k of keys.slice(0, Math.max(0, keys.length - 2000))) delete cache[k];
  if (!file) return;
  try {
    mkdirSync(dirname(file), { recursive: true });
    const part = `${file}.${process.pid}.part`;
    writeFileSync(part, JSON.stringify(cache));
    renameSync(part, file);
  } catch {
    // The build still succeeds; it only recomputes.
  }
}

/**
 * The facts of the engine's own modules, as a build of any game asks for
 * them: each web host file's compressed size and each host's probe. Written
 * to ENGINE_FACTS when the engine is packed (scripts/pack.sh).
 */
export async function engineFacts(): Promise<Record<string, unknown>> {
  const facts: Record<string, unknown> = {};
  const hosts: Array<[string, Array<"2d" | "3d">]> = [["web", ["2d", "3d"]], ["web-publish", ["2d", "3d"]]];
  for (const [name, profiles] of hosts) {
    const dir = join(ENGINE_ROOT, "dist", name);
    if (!existsSync(dir)) continue;
    const files = walk(dir).filter((path) => !path.endsWith(".d.ts") && !path.endsWith(".map"));
    const sizes = await sizesOfFiles(files, name !== "web");
    files.forEach((path, i) => {
      facts[sizeKey(sizes[i]!.codec, new Uint8Array(readFileSync(path)))] = { size: sizes[i]!.size, codec: sizes[i]!.codec };
    });
    const [glue, wasm] = [join(dir, "origin-engine.js"), join(dir, "origin-engine_bg.wasm")];
    for (const profile of profiles) {
      const probe = await probeOf(glue, wasm, profile);
      if (probe) facts[probeKey(glue, wasm, profile)] = probe;
      else process.stderr.write(`engine facts: dist/${name} did not answer its ${profile} probe; a game's first build reads it instead\n`);
    }
  }
  return facts;
}

function sizeKey(codec: SizeRow["codec"], bytes: Uint8Array): string {
  return `size:${codec}:${sha256(bytes)}`;
}

function probeKey(glue: string, wasm: string, profile: "2d" | "3d"): string {
  return `probe:${profile}:${sha256(new Uint8Array(readFileSync(glue)))}:${sha256(new Uint8Array(readFileSync(wasm)))}`;
}

/**
 * The brotli quality a build's sizes are measured at: 11, what a host serves
 * and the size gate counts, for a publish build; 5 for a development build.
 * Quality 11 of the 61 MB development engine takes a core for over five
 * minutes, quality 5 about 3 s (12.96 MB against -q 11's 9.85 MB). A
 * development build's sizes only orient: its engine is not the one a player
 * downloads, and its codec says it is not -q 11.
 */
function brotliQuality(publish: boolean): 11 | 5 {
  return publish ? 11 : 5;
}

/** Each file compressed as it is served, the files at once, one per core. */
export async function sizesOfFiles(paths: readonly string[], publish: boolean): Promise<Array<{ bytes: number; size: number; codec: SizeRow["codec"] }>> {
  const sizes = new Array<{ bytes: number; size: number; codec: SizeRow["codec"] }>(paths.length);
  let next = 0;
  const worker = async () => {
    for (let i = next++; i < paths.length; i = next++) sizes[i] = await compressedSize(new Uint8Array(readFileSync(paths[i]!)), brotliQuality(publish));
  };
  const workers = Math.min(paths.length, availableParallelism());
  buildTrace("size-workers", { workers, files: paths.length });
  await Promise.all(Array.from({ length: workers }, worker));
  return sizes;
}

async function compressedSize(bytes: Uint8Array, quality: 11 | 5): Promise<{ bytes: number; size: number; codec: SizeRow["codec"] }> {
  const brotli = Boolean(Bun.which("brotli"));
  const codec: SizeRow["codec"] = brotli ? `brotli-${quality}` : "gzip-9";
  const key = sizeKey(codec, bytes);
  const hit = factGet(key) as { size: number; codec: SizeRow["codec"] } | undefined;
  buildTrace("size-fact", { key, hit: hit !== undefined, bytes: bytes.length });
  if (hit) return { bytes: bytes.length, ...hit };
  let out: { size: number; codec: SizeRow["codec"] } | null = null;
  if (brotli) {
    const p = Bun.spawn(["brotli", "-q", String(quality), "-c"], { stdin: bytes, stdout: "pipe", stderr: "ignore" });
    const [code, compressed] = await Promise.all([p.exited, new Response(p.stdout).arrayBuffer()]);
    if (code === 0) out = { size: compressed.byteLength, codec };
  }
  out ??= { size: Bun.gzipSync(bytes, { level: 9 }).length, codec: "gzip-9" };
  factPut(key, out);
  buildTrace("size-complete", { key, ...out });
  return { bytes: bytes.length, ...out };
}

/**
 * The probe build and members the copied web host serves: its own hello,
 * under bun, from an engine of the game's profile.
 */
export async function probeOf(glue: string, wasm: string, profile: "2d" | "3d"): Promise<{ build: string; members: string[] } | null> {
  const key = probeKey(glue, wasm, profile);
  const hit = factGet(key) as { build: string; members: string[] } | undefined;
  buildTrace("probe-fact", { profile, hit: hit !== undefined });
  if (hit) return hit;
  const probe = await probeOfUncached(glue, wasm, profile);
  buildTrace("probe-complete", { profile, ok: probe !== null });
  if (probe) factPut(key, probe);
  return probe;
}

async function probeOfUncached(glue: string, wasm: string, profile: "2d" | "3d"): Promise<{ build: string; members: string[] } | null> {
  const script = `
    const glue = await import(${JSON.stringify(pathToFileURL(glue).href)});
    const { loadWebHost } = await import(${JSON.stringify(pathToFileURL(join(here, "..", "web", "host.ts")).href)});
    const { og } = await import(${JSON.stringify(pathToFileURL(join(here, "..", "index.ts")).href)});
    const { createEngine } = await import(${JSON.stringify(pathToFileURL(join(here, "..", "runtime.ts")).href)});
    const { readFileSync } = await import("node:fs");
    const { fileCapabilityHost } = await import(${JSON.stringify(pathToFileURL(join(here, "modules.ts")).href)});
    await loadWebHost(glue, readFileSync(${JSON.stringify(wasm)}), undefined, fileCapabilityHost(${JSON.stringify(dirname(wasm))}));
    const e = createEngine(og.game({}), {project: {profile: ${JSON.stringify(profile)}}});
    if (!e.ok) throw new Error(e.reason);
    const hello = JSON.parse(e.value.call(JSON.stringify({ jsonrpc: "2.0", id: 1, method: "hello", params: { hostBuildId: ${JSON.stringify(HOST_BUILD_ID)} } }))).result;
    console.log(JSON.stringify({ build: hello.build, members: hello.members }));
  `;
  const r = Bun.spawnSync(["bun", "-e", script], { stdout: "pipe", stderr: "pipe" });
  if (r.exitCode !== 0) return null;
  const line = new TextDecoder().decode(r.stdout).trim().split("\n").pop() ?? "";
  try {
    return JSON.parse(line) as { build: string; members: string[] };
  } catch {
    return null;
  }
}
