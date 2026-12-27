#!/usr/bin/env bun
// `og`, the launcher: the command an author installs
// once (install.sh, install.ps1: ~/.origin/bin/og) and runs for every
// engine version. It reads the version a project pins (og-project.json's
// engine), makes sure that version is in the cache, and runs that
// version's own og with OG_ENGINE_PACKAGE set to it, so two games pinned to
// two versions each run theirs, and a version never changes under a game.
//
//   og <command> [args...]           the pinned version's og (outside a project: the newest installed one,
//                                    else the newest build)
//   og create <dir> [--engine <v>] [...] scaffold a game with that version's create (default: dev, the newest build)
//   og upgrade [project] [--to <v>] [...]
//                                    move a game to <v> (default: dev, the newest build): that version's og upgrade,
//                                    which edits og-project.json's pin and lists what to change
//   og engine install <v|latest|dev> download, verify and unpack a version
//   og engine list                   the installed versions
//   og engine prune [--keep <v>]... [--dry-run]
//                                    remove installed versions but the newest, the current project's pin and --keep
//   og engine path [<v>]             the installed dist of a version, latest or dev (the pinned one by default)
//
// Where <v> names a version, `dev` is the newest build of engine main
// (main/latest.json under ORIGIN_ENGINE_BUILDS) and the default everywhere;
// `latest` is the newest signed release, used only when named. A project
// always pins the concrete version either one named.
//
// The cache is `$ORIGIN_ENGINE_CACHE` (default ~/.cache/origin-engine), each
// version at engines/<version>/<target>/, the archive's root directory.
// An explicit development pin x.y.z+<sha> installs the archive and SHA-256
// that <sha>/build.json under ORIGIN_ENGINE_BUILDS names, or the matching installed build. A release install
// downloads <downloads>/<v>/SHA256SUMS and SHA256SUMS.minisig,
// verifies the signature with the engine's public key, downloads the
// target's archive and checks its sha256 against the signed list, unpacks it
// into a temporary directory beside the cache and renames it into place: an
// installed version is complete or absent, two launchers installing at once
// leave one copy, and nothing writes into it after. Its files keep the
// archive's modes rather than being made read-only: every version's own
// tools copy files out of it (create's template, og build's wasm, snippets
// and basis/) and keep the modes they copy, so read-only files would make a
// new game's sources unwritable and a second build fail. `$ORIGIN_ENGINE_DOWNLOADS`
// (default https://origingame.ai/downloads/engine) may be a URL or a local
// directory; `$ORIGIN_ENGINE_PUBKEY` replaces the key for a test channel.
// `$OG_ENGINE_VERSION` (a version, latest or dev) runs it whatever the project pins.
//
// An install reports its progress as events (InstallEvent): JSON Lines on stdout with --json (`og engine
// install --json`, or any command given --json that has to install its
// engine first), JSON Lines on stderr when stderr is not a terminal, and
// prose on a terminal. Launcher-owned --json commands end with one result
// carrying ok:boolean after these typed events; forwarded commands leave
// their terminal result to the child. Downloads retry network failures with backoff
// (ORIGIN_ENGINE_RETRIES, default 5 attempts; ORIGIN_ENGINE_RETRY_MS, default
// 1000, doubling) and resume an interrupted archive with a Range request
// from cache/tmp/; nothing reaches engines/ before its sha256 verifies.
//
// It needs bun (the engine runs on it) and tar (Windows 10 and later carry
// tar.exe). Two files: og.ts and the minisign verifier it shares with the
// engine (packages/engine/src/node/minisign.ts); install.sh and install.ps1
// carry both (packages/launcher/build.ts).

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { closeSync, existsSync, lstatSync, mkdirSync, mkdtempSync, openSync, readdirSync, readFileSync, readlinkSync, readSync, renameSync, rmSync, statSync, symlinkSync, writeFileSync, writeSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { DOWNLOADS, ENGINE_PUBKEY, MinisignError, verifyMinisign } from "../engine/src/node/minisign.ts";
import { ENGINE_PIN_RE, METADATA, ProjectMetadataError, readProjectMetadata, type ProjectErrorCode } from "../engine/src/node/project-metadata.ts";
import projectInputs from "./project-inputs.json";

export const LAUNCHER_VERSION = "7";
export { ENGINE_PIN_RE };
/** Only releases can be published as latest. */
export const VERSION_RE = /^\d+\.\d+\.\d+$/;
export const BUILDS = "https://origin-engine-builds.s3.bhs.io.cloud.ovh.net";
const TARGETS: Record<string, string> = {
  "linux-x64": "x86_64-unknown-linux-gnu",
  "darwin-arm64": "aarch64-apple-darwin",
  "win32-x64": "x86_64-pc-windows-msvc",
};

export interface Config {
  cache: string;
  downloads: string;
  builds?: string;
  pubkey: string;
  target: string;
}

export function config(env = process.env): Config {
  const target = TARGETS[`${process.platform}-${process.arch}`];
  if (!target) fail(`the engine ships no build for ${process.platform}-${process.arch} (it ships ${Object.keys(TARGETS).join(", ")})`, "unsupported_target");
  return {
    cache: resolve(env.ORIGIN_ENGINE_CACHE || join(homedir(), ".cache", "origin-engine")),
    downloads: (env.ORIGIN_ENGINE_DOWNLOADS || DOWNLOADS).replace(/\/+$/, ""),
    builds: env.ORIGIN_ENGINE_BUILDS?.replace(/\/+$/, ""),
    pubkey: env.ORIGIN_ENGINE_PUBKEY || ENGINE_PUBKEY,
    target,
  };
}

/**
 * Why a launcher command failed: stable codes a tool branches on. `retryable`
 * says whether running the same command again may succeed.
 */
export type ErrorCode =
  | ProjectErrorCode
  | "network" // the channel did not answer, or answered an HTTP error other than 404
  | "not_found" // no such version (or no archive for this target)
  | "checksum" // the archive does not match the signed SHA256SUMS
  | "signature" // SHA256SUMS is not signed by the engine's key
  | "disk_full" // no space left (or a quota) in the cache
  | "unpack" // the archive does not unpack into this version's dist
  | "no_pin" // the project pins no engine version, or not a version
  | "usage" // the command or a version string is wrong
  | "unsupported_target" // the engine ships no build for this platform
  | "internal"; // anything else: the launcher's own bug
const RETRYABLE: ReadonlySet<ErrorCode> = new Set(["network", "checksum"]);

export class LauncherError extends Error {
  constructor(message: string, readonly code: ErrorCode = "usage", readonly retryable = RETRYABLE.has(code)) {
    super(message);
  }
}
function fail(why: string, code: ErrorCode = "usage", retryable?: boolean): never {
  throw new LauncherError(why, code, retryable);
}
function checkPin(v: string): void {
  if (!ENGINE_PIN_RE.test(v)) fail(`${v} is not an engine version (x.y.z, x.y.z+<40 lowercase hex digits>, latest or dev)`);
}
const note = (s: string) => process.stderr.write(`og: ${s}\n`);
const writeResult = (result: { ok: boolean; [key: string]: unknown }) => writeSync(1, `${JSON.stringify(result)}\n`);

/** An install's progress, in order: resolve, download (repeated) with retries, verify, unpack, installed; or error. */
export type InstallEvent =
  | { event: "resolve"; version: string; target: string }
  | { event: "download"; bytes: number; total: number | null }
  | { event: "retry"; attempt: number; max: number; reason: string; delayMs: number }
  | { event: "verify" }
  | { event: "unpack" }
  | { event: "installed"; version: string; path: string; cached: boolean }
  | { event: "error"; code: ErrorCode; message: string; retryable: boolean };
export type Report = (e: InstallEvent) => void;
export const silent: Report = () => {};

/** Events as JSON Lines on a descriptor (1 stdout, 2 stderr), written synchronously so none is lost at exit. */
export const jsonLines = (fd: number): Report => (e) => {
  writeSync(fd, `${JSON.stringify(e)}\n`);
};

/** Events as prose on stderr, the download as a percentage redrawn in place on a terminal. */
function prose(): Report {
  let version = "";
  let started = false;
  const tty = Boolean(process.stderr.isTTY);
  const mb = (n: number) => (n / 1e6).toFixed(1);
  return (e) => {
    if (e.event === "resolve") version = e.version;
    else if (e.event === "download") {
      if (!started) note(`downloading engine ${version} for ${config().target}`);
      started = true;
      if (tty && e.total) process.stderr.write(`\rog: ${Math.floor((e.bytes / e.total) * 100)}% (${mb(e.bytes)} of ${mb(e.total)} MB)${e.bytes === e.total ? "\n" : ""}`);
    } else if (e.event === "retry") note(`${e.reason}; retrying in ${Math.round(e.delayMs / 100) / 10} s (attempt ${e.attempt} of ${e.max})`);
    else if (e.event === "installed" && !e.cached) note(`installed engine ${e.version} in ${e.path}`);
    else if (e.event === "error") note(e.message);
  };
}

/** Where a command's install events go (InstallEvent): stdout with --json, else prose on a terminal and JSON Lines on any other stderr. */
export function reporterFor(argv: string[], stderrIsTTY = Boolean(process.stderr.isTTY)): { report: Report; stdout: boolean } {
  if (argv.includes("--json")) return { report: jsonLines(1), stdout: true };
  if (argv[0] === "engine" || stderrIsTTY) return { report: prose(), stdout: false };
  return { report: jsonLines(2), stdout: false };
}

// ---------------------------------------------------------------- downloads

const env = (name: string, fallback: number) => {
  const n = Number(process.env[name]);
  return Number.isFinite(n) && process.env[name] !== "" && process.env[name] !== undefined ? n : fallback;
};
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const isUrl = (base: string) => /^https?:\/\//.test(base);

/** An HTTP answer that is not a success, as its error: a `missing` status (404 unless given) not_found; 408, 429 and 5xx retryable network; the rest network. */
function httpError(url: string, r: Response, missing: readonly number[] = [404]): LauncherError {
  const why = `${url}: ${r.status} ${r.statusText}`;
  if (missing.includes(r.status)) return new LauncherError(why, "not_found");
  return new LauncherError(why, "network", r.status === 408 || r.status === 429 || r.status >= 500);
}

/** A thrown value as the launcher's error: a refused connection or a reset stream is a retryable network error, a full disk disk_full. */
function asLauncherError(e: unknown): LauncherError {
  if (e instanceof LauncherError) return e;
  if (e instanceof ProjectMetadataError) return new LauncherError(e.message, e.code, false);
  if (e instanceof MinisignError) return new LauncherError(e.message, "signature");
  const err = e as { code?: string; name?: string; message?: string };
  if (err?.code === "ENOSPC" || err?.code === "EDQUOT") return new LauncherError(`no space left in the engine cache: ${err.message}`, "disk_full");
  if (err?.name === "AbortError" || err?.name === "TimeoutError" || err instanceof TypeError || /^(ECONN|ENOTFOUND|EAI_|ETIMEDOUT|EPIPE|ENETUNREACH|EHOSTUNREACH)/.test(err?.code ?? ""))
    return new LauncherError(`network: ${err?.message ?? String(e)}`, "network", true);
  return new LauncherError(err?.message ?? String(e), "internal");
}

/** Runs `f` until it succeeds, retrying a retryable error with doubling delays and reporting each retry. */
async function withRetry<T>(report: Report, f: () => Promise<T>): Promise<T> {
  const max = Math.max(1, env("ORIGIN_ENGINE_RETRIES", 5));
  for (let attempt = 1; ; attempt++) {
    try {
      return await f();
    } catch (e) {
      const err = asLauncherError(e);
      if (!err.retryable || attempt >= max) throw err;
      const delayMs = Math.min(30_000, env("ORIGIN_ENGINE_RETRY_MS", 1000) * 2 ** (attempt - 1));
      report({ event: "retry", attempt: attempt + 1, max, reason: err.message, delayMs });
      await sleep(delayMs);
    }
  }
}

/** A fetch that is aborted once no bytes arrive for ORIGIN_ENGINE_IDLE_MS (default 30 s): a stalled connection is retried, not waited on. */
async function fetchIdle(url: string, init: RequestInit = {}): Promise<{ response: Response; body: AsyncIterable<Uint8Array>; done: () => void }> {
  const idle = env("ORIGIN_ENGINE_IDLE_MS", 30_000);
  const abort = new AbortController();
  let timer = setTimeout(() => abort.abort(), idle);
  const poke = () => {
    clearTimeout(timer);
    timer = setTimeout(() => abort.abort(), idle);
  };
  const response = await fetch(url, { ...init, signal: abort.signal });
  poke();
  const reader = response.body?.getReader();
  const body = {
    async *[Symbol.asyncIterator]() {
      if (!reader) return;
      for (;;) {
        const { value, done } = await reader.read();
        if (done) return;
        poke();
        yield value;
      }
    },
  };
  return { response, body, done: () => clearTimeout(timer) };
}

async function fetchBytes(c: Config, path: string, report: Report = silent, missing?: readonly number[]): Promise<Uint8Array> {
  const base = c.downloads;
  if (!isUrl(base)) {
    const file = join(base.replace(/^file:\/\//, ""), path);
    if (!existsSync(file)) fail(`${file}: no such file`, "not_found");
    return new Uint8Array(readFileSync(file));
  }
  return withRetry(report, async () => {
    const url = `${base}/${path}`;
    const { response, body, done } = await fetchIdle(url);
    try {
      if (!response.ok) throw httpError(url, response, missing);
      const parts: Uint8Array[] = [];
      for await (const chunk of body) parts.push(chunk);
      return new Uint8Array(Buffer.concat(parts));
    } finally {
      done();
    }
  });
}

/**
 * Downloads `path` into `part`, resuming from what `part` already holds with
 * a Range request (a server that ignores it sends the whole file, which
 * replaces the part). Reports the bytes every 1 % or 500 ms, and once at
 * the end. A failure leaves the part for the next attempt.
 */
async function download(c: Config, path: string, part: string, report: Report): Promise<void> {
  const base = c.downloads;
  if (!isUrl(base)) {
    const file = join(base.replace(/^file:\/\//, ""), path);
    if (!existsSync(file)) fail(`${file}: no such file`, "not_found");
    const bytes = readFileSync(file);
    writeFileSync(part, bytes);
    report({ event: "download", bytes: bytes.length, total: bytes.length });
    return;
  }
  const url = `${base}/${path}`;
  let have = existsSync(part) ? statSync(part).size : 0;
  const { response, body, done } = await fetchIdle(url, have > 0 ? { headers: { Range: `bytes=${have}-` } } : {});
  let fd: number | undefined;
  try {
    if (response.status === 416) {
      // The part is not a prefix of this file (larger, or of another upload): start over.
      rmSync(part, { force: true });
      fail(`${url}: the partial download does not fit the file; starting over`, "network", true);
    }
    if (!response.ok) throw httpError(url, response);
    let total: number | null;
    const range = /^bytes (\d+)-\d+\/(\d+|\*)$/.exec(response.headers.get("content-range") ?? "");
    if (response.status === 206 && range && Number(range[1]) === have) {
      total = range[2] === "*" ? null : Number(range[2]);
      fd = openSync(part, "a");
    } else {
      have = 0;
      const length = Number(response.headers.get("content-length"));
      total = Number.isFinite(length) && length > 0 ? length : null;
      fd = openSync(part, "w");
    }
    let shownBytes = -1;
    let shownAt = 0;
    const show = (final: boolean) => {
      const now = Date.now();
      const step = total ? total / 100 : Number.POSITIVE_INFINITY;
      if (final || shownBytes < 0 || have - shownBytes >= step || now - shownAt >= 500) {
        report({ event: "download", bytes: have, total });
        shownBytes = have;
        shownAt = now;
      }
    };
    show(false);
    for await (const chunk of body) {
      writeSync(fd, chunk);
      have += chunk.length;
      show(false);
    }
    if (total !== null && have !== total) fail(`${url}: the connection ended at ${have} of ${total} bytes`, "network", true);
    if (shownBytes !== have) show(true);
  } finally {
    done();
    if (fd !== undefined) closeSync(fd);
  }
}

/** A file's sha256, read in chunks. */
function sha256File(file: string): string {
  const hash = createHash("sha256");
  const fd = openSync(file, "r");
  try {
    const buf = Buffer.alloc(1 << 20);
    for (let n; (n = readSync(fd, buf, 0, buf.length, null)) > 0; ) hash.update(buf.subarray(0, n));
  } finally {
    closeSync(fd);
  }
  return hash.digest("hex");
}

/** The newest verified publication (latest/manifest.json). */
export async function latest(c: Config, report: Report = silent): Promise<string> {
  const m = JSON.parse(new TextDecoder().decode(await fetchBytes(c, "latest/manifest.json", report))) as { version?: string };
  if (!m.version || !VERSION_RE.test(m.version)) fail(`${c.downloads}/latest/manifest.json names no version`, "not_found");
  return m.version;
}

/** The newest development build of engine main (main/latest.json), when it was built for this computer. */
export async function newestBuild(c: Config, report: Report = silent): Promise<string> {
  const pointer = await fetchBytes({ ...c, downloads: c.builds || BUILDS }, "main/latest.json", report, [403, 404]);
  const m = JSON.parse(new TextDecoder().decode(pointer)) as { version?: string; targets?: Record<string, unknown> };
  if (!m.version?.includes("+") || !ENGINE_PIN_RE.test(m.version)) fail("main/latest.json names no development build", "not_found");
  if (!m.targets?.[c.target]) fail(`the newest development build, ${m.version}, has no ${c.target} archive`, "not_found");
  return m.version;
}

// ---------------------------------------------------------------- the cache

export const distDir = (c: Config, v: string) => join(c.cache, "engines", v, c.target);
const ogExe = (dist: string) => join(dist, "bin", process.platform === "win32" ? "og.exe" : "og");
function matchesBuild(dist: string, v: string): boolean {
  try {
    const { build } = JSON.parse(readFileSync(join(dist, "origin-engine.json"), "utf8"));
    const revision = v.split("+")[1];
    return build?.version === v && (revision === undefined || build.revision === revision);
  } catch {
    return false;
  }
}
const isInstalled = (c: Config, v: string) => ENGINE_PIN_RE.test(v) && matchesBuild(distDir(c, v), v);

/**
 * Holds `lock` (a directory naming its owner's pid) while `f` runs: one
 * download of a version at a time, so two launchers never write one part.
 * A lock whose owner is gone is taken over.
 */
async function locked<T>(lock: string, f: () => Promise<T>): Promise<T> {
  for (;;) {
    try {
      mkdirSync(lock);
      writeFileSync(join(lock, "pid"), String(process.pid));
      break;
    } catch (e) {
      if ((e as { code?: string }).code !== "EEXIST") throw e;
      const pidFile = join(lock, "pid");
      const owner = Number(existsSync(pidFile) ? readFileSync(pidFile, "utf8") : NaN);
      let alive = true;
      if (Number.isInteger(owner) && owner > 0) {
        try {
          process.kill(owner, 0);
        } catch (err) {
          // EPERM means the PID exists and belongs to another user: still alive.
          alive = (err as { code?: string }).code === "EPERM";
        }
      } else {
        // A crash between mkdirSync and writeFileSync leaves an empty lock dir:
        // allow a brief grace period for a concurrent creator, then reclaim it.
        try {
          if (Date.now() - statSync(lock).mtimeMs > 2000) alive = false;
        } catch {
          alive = false;
        }
      }
      if (!alive) rmSync(lock, { recursive: true, force: true });
      else await sleep(200);
    }
  }
  try {
    return await f();
  } finally {
    rmSync(lock, { recursive: true, force: true });
  }
}

async function archiveSource(c: Config, v: string, name: string, report: Report) {
  const revision = v.split("+")[1];
  if (revision) {
    const source = { ...c, downloads: c.builds || BUILDS };
    // The builds bucket grants reads but not listing, so a build.json never published answers 403, not 404.
    const pointer = await fetchBytes(source, `${revision}/build.json`, report, [403, 404]).catch((e) => {
      if (e instanceof LauncherError && e.code === "not_found") fail(`development build ${v} is not published (${e.message})`, "not_found");
      throw e;
    });
    const build = JSON.parse(new TextDecoder().decode(pointer));
    const target = build?.targets?.[c.target];
    const path = `${revision}/${c.target}.tar.gz`;
    if (build?.version !== v || build.revision !== revision || !target) fail(`development build ${v} has no ${c.target} archive`, "not_found");
    const base = isUrl(source.downloads) ? source.downloads : BUILDS;
    if (target.url !== `${base}/${path}` || !/^[0-9a-f]{64}$/.test(target.sha256)) fail(`invalid archive metadata for ${v}`, "checksum");
    return { source, path, want: target.sha256 as string };
  }
  const sums = await fetchBytes(c, `${v}/SHA256SUMS`, report);
  const sig = new TextDecoder().decode(await fetchBytes(c, `${v}/SHA256SUMS.minisig`, report));
  verifyMinisign(sums, sig, c.pubkey);
  const line = new TextDecoder().decode(sums).split("\n").find((l) => l.trim().endsWith(`  ${name}.tar.gz`));
  if (!line) fail(`engine ${v} has no ${c.target} archive (SHA256SUMS lists none)`, "not_found");
  return { source: c, path: `${v}/${name}.tar.gz`, want: line.trim().split(/\s+/)[0]! };
}

/** Installs version `v` unless it is installed, reporting its progress; returns its dist directory. */
export async function install(c: Config, v: string, report: Report = silent): Promise<string> {
  checkPin(v);
  const dist = distDir(c, v);
  report({ event: "resolve", version: v, target: c.target });
  if (isInstalled(c, v)) {
    report({ event: "installed", version: v, path: dist, cached: true });
    return dist;
  }
  const tmpRoot = join(c.cache, "tmp");
  try {
    mkdirSync(tmpRoot, { recursive: true });
    const name = `origin-engine-${v}-${c.target}`;
    await locked(join(tmpRoot, `${name}.lock`), async () => {
      if (isInstalled(c, v)) return;
      if (existsSync(dist)) fail(`${dist}/origin-engine.json does not match engine ${v}`, "unpack");
      const { source, path, want } = await archiveSource(c, v, name, report);
      const part = join(tmpRoot, `${name}.tar.gz.part`);
      // A download and its check are one attempt: a part that does not match is deleted and fetched again.
      await withRetry(report, async () => {
        await download(source, path, part, report);
        report({ event: "verify" });
        const got = sha256File(part);
        if (got !== want) {
          rmSync(part, { force: true });
          fail(`${name}.tar.gz is ${got}; expected ${want}`, "checksum");
        }
      });
      report({ event: "unpack" });
      const tmp = mkdtempSync(join(tmpRoot, `${v}-`));
      try {
        const r = spawnSync("tar", ["-xzf", part], { cwd: tmp, encoding: "utf8" });
        if (r.error || r.status !== 0) {
          const why = r.error?.message ?? r.stderr.trim();
          fail(`unpacking ${name}.tar.gz failed: ${why}`, /no space left|disk quota/i.test(why) ? "disk_full" : "unpack");
        }
        const root = join(tmp, name);
        if (!matchesBuild(root, v)) fail(`${name}.tar.gz origin-engine.json does not match engine ${v}`, "unpack");
        if (!existsSync(ogExe(root))) fail(`${name}.tar.gz has no ${ogExe(root).slice(root.length + 1)}`, "unpack");
        mkdirSync(dirname(dist), { recursive: true });
        try {
          renameSync(root, dist);
        } catch (e) {
          // Another launcher installed it meanwhile: keep that one.
          if (!isInstalled(c, v)) throw e;
        }
      } finally {
        rmSync(tmp, { recursive: true, force: true });
      }
      rmSync(part, { force: true });
    });
  } catch (e) {
    throw asLauncherError(e);
  }
  report({ event: "installed", version: v, path: dist, cached: false });
  return dist;
}

/** The installed versions, newest first. */
export function installed(c: Config): string[] {
  const dir = join(c.cache, "engines");
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((v) => isInstalled(c, v))
    .sort((a, b) => compareVersions(b, a) || builtAt(c, b) - builtAt(c, a));
}

/** When a version was built: its directory keeps the archive's time. Builds of one x.y.z differ only in this. */
const builtAt = (c: Config, v: string): number => statSync(distDir(c, v)).mtimeMs;

/** Orders concrete versions by x.y.z; a build's +<commit> has no order. */
export function compareVersions(a: string, b: string): number {
  const x = a.split("+", 1)[0]!.split(".").map(Number);
  const y = b.split("+", 1)[0]!.split(".").map(Number);
  for (let i = 0; i < x.length; i++) if (x[i] !== y[i]) return x[i]! < y[i]! ? -1 : 1;
  return 0;
}

// ---------------------------------------------------------------- projects

/** The sole project marker, at or above `from`. */
export function projectRoot(from: string): string | undefined {
  let dir = resolve(from);
  if (existsSync(dir) && statSync(dir).isFile()) dir = dirname(dir);
  for (;;) {
    try { lstatSync(join(dir, METADATA)); return dir; }
    catch (e) { if ((e as NodeJS.ErrnoException).code !== "ENOENT") throw e; }
    const up = dirname(dir);
    if (up === dir) return undefined;
    dir = up;
  }
}

/** The only project pin. No old-format detection or fallback. */
export function pinOf(root: string): string {
  return readProjectMetadata(root).engine;
}

// Generated by og api gen from the CLI action registry, and checked by og api check.
const PROJECT_INPUTS: Readonly<Record<string, { input: number; flags: readonly string[] }>> = projectInputs;

/** Explicit --project, then a declared project input, else cwd. Texture bake uses view/image pairs. */
export function projectOf(args: string[], cwd = process.cwd(), command?: string): string | undefined {
  const projection = command === "bake" && args[0] === "textures";
  let selected: string | undefined;
  for (let i = 0; i < args.length; i++) {
    const a = args[i]!;
    if (a === "--") break;
    if (a === "--project") {
      const value = args[++i];
      if (!value || value.startsWith("--")) fail("--project needs a value");
      if (!projection) {
        if (selected !== undefined) fail("duplicate --project option");
        selected = value;
      }
    }
  }
  if (selected !== undefined) {
    const root = projectRoot(resolve(cwd, selected));
    if (!root) fail(`${selected}: no og-project.json`);
    return root;
  }
  const words = [command ?? "", ...args];
  const path = Object.keys(PROJECT_INPUTS).filter((path) => path.split(" ").every((word, i) => words[i] === word)).sort((a, b) => b.length - a.length)[0];
  if (path !== undefined) {
    const spec = PROJECT_INPUTS[path]!;
    const flags = new Set(["--help", "-h", ...spec.flags.map((name) => `--${name}`)]);
    const positional: string[] = [];
    for (let i = path.split(" ").length - 1; i < args.length; i++) {
      const a = args[i]!;
      if (a === "--") {
        positional.push(...args.slice(i + 1));
        break;
      }
      if (a.startsWith("-")) {
        if (!flags.has(a) && !a.includes("=")) i++;
      } else positional.push(a);
    }
    const input = positional[spec.input];
    if (input !== undefined) {
      const p = resolve(cwd, input);
      if (existsSync(p)) {
        const root = projectRoot(p);
        if (root) return root;
      }
    }
  }
  return projectRoot(cwd);
}

/**
 * Points `<project>/node_modules/@origingame/engine` at a dist's engine/ (a
 * symlink; a junction on Windows): the engine as a package, which the
 * project's type check, the bundler and an editor resolve by its `exports`.
 * The version's own og keeps it too; this makes it before the first run
 * (`og create`, `og upgrade`).
 */
export function linkEngine(root: string, dist: string) {
  const link = join(root, "node_modules", "@origingame", "engine");
  const target = join(dist, "engine");
  try {
    const st = lstatSync(link);
    if (st.isSymbolicLink() && resolve(dirname(link), readlinkSync(link)) === resolve(target)) return;
    if (!st.isSymbolicLink()) return; // a directory og dev made in an engine checkout: not ours
  } catch {}
  mkdirSync(dirname(link), { recursive: true });
  if (process.platform === "win32") {
    try { rmSync(link, { force: true }); } catch {}
    symlinkSync(target, link, "junction");
    return;
  }
  const tmp = `${link}.tmp-${process.pid}-${Date.now()}`;
  try {
    symlinkSync(target, tmp, "dir");
    renameSync(tmp, link);
  } catch (err) {
    try { rmSync(tmp, { force: true }); } catch {}
    throw err;
  }
}

// ---------------------------------------------------------------- commands

/** Runs a version's own og, which stops when the launcher named in OG_LAUNCHER_PID is gone, however it was stopped. */
function exec(dist: string, args: string[], cwd = process.cwd()): number {
  const r = spawnSync(ogExe(dist), args, { cwd, stdio: "inherit", env: { ...process.env, OG_ENGINE_PACKAGE: join(dist, "engine"), OG_LAUNCHER_PID: String(process.pid) } });
  if (r.error) fail(`cannot start ${ogExe(dist)} (${r.error.message})`, "internal");
  return r.status ?? 1;
}

const optValue = (args: string[], name: string): string | undefined => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : undefined;
};
const without = (args: string[], name: string): string[] => {
  const i = args.indexOf(name);
  return i < 0 ? args : [...args.slice(0, i), ...args.slice(i + 2)];
};

async function resolveVersion(c: Config, v: string, report: Report = silent): Promise<string> {
  return v === "latest" ? latest(c, report) : v === "dev" ? newestBuild(c, report) : v;
}

/** The version a command runs: OG_ENGINE_VERSION, the project's pin, the newest installed, the newest build. */
async function versionFor(c: Config, root: string | undefined, report: Report = silent): Promise<string> {
  // A forced version must not hide a broken/unsupported project.
  const pin = root ? pinOf(root) : undefined;
  const forced = process.env.OG_ENGINE_VERSION;
  if (forced) return resolveVersion(c, forced, report);
  if (pin) return pin;
  return installed(c)[0] ?? (await newestBuild(c, report));
}

async function engineCommand(c: Config, args: string[], out: { report: Report; stdout: boolean }): Promise<number> {
  const [sub, ...rest] = args;
  const positional: string[] = [];
  const projectArgs: string[] = [];
  const keep = new Set<string>();
  let dry = false;
  for (let i = 0; i < rest.length; i++) {
    const arg = rest[i]!;
    if (arg === "--json") continue;
    if (arg === "--project" || (arg === "--keep" && sub === "prune")) {
      const value = rest[++i];
      if (!value || value.startsWith("--")) fail(`${arg} needs a value`);
      if (arg === "--project") projectArgs.push(arg, value);
      else {
        checkPin(value);
        keep.add(value);
      }
    } else if (arg === "--dry-run" && sub === "prune") dry = true;
    else if (arg.startsWith("-")) fail(`unknown option ${arg}`);
    else positional.push(arg);
  }
  if (positional.length > (sub === "install" || sub === "path" ? 1 : 0)) fail(`unexpected argument ${positional.at(-1)}`);
  switch (sub) {
    case "install": {
      // A version, else (in a project) the version it runs: its pin.
      const given = positional[0];
      const root = projectOf(projectArgs);
      if (!given && !root) fail("usage: og engine install [<version>|latest|dev] [--json] (the version, or run it in a project to install its pin)");
      const v = given ? await resolveVersion(c, given, out.report) : await versionFor(c, root, out.report);
      const was = isInstalled(c, v);
      const dist = await install(c, v, out.report);
      if (out.stdout) writeResult({ ok: true, command: "engine install", version: v, path: dist, cached: was });
      else if (was) process.stdout.write(`engine ${v} is installed: ${dist}\n`);
      return 0;
    }
    case "list": {
      const root = projectOf(projectArgs);
      const pin = root ? pinOf(root) : undefined;
      const versions = installed(c).map((version) => ({ version, path: distDir(c, version), pinned: version === pin }));
      if (out.stdout) writeResult({ ok: true, command: "engine list", target: c.target, pin: pin ?? null, versions });
      else for (const v of versions) process.stdout.write(`${v.version}${v.pinned ? "  (this project's pin)" : ""}  ${v.path}\n`);
      return 0;
    }
    case "path": {
      const root = projectOf(projectArgs);
      const v = positional[0] ? await resolveVersion(c, positional[0], out.report) : await versionFor(c, root, out.report);
      checkPin(v);
      if (!isInstalled(c, v)) fail(`engine ${v} is not installed (og engine install ${v})`);
      if (out.stdout) writeResult({ ok: true, command: "engine path", version: v, path: distDir(c, v) });
      else process.stdout.write(`${distDir(c, v)}\n`);
      return 0;
    }
    case "prune": {
      const all = installed(c);
      const newest = all[0];
      if (newest) keep.add(newest);
      const root = projectOf(projectArgs);
      const pin = root ? pinOf(root) : undefined;
      if (pin) keep.add(pin);
      const removed: string[] = [];
      for (const v of all) {
        if (keep.has(v)) continue;
        removed.push(v);
        if (!out.stdout) process.stdout.write(`${dry ? "would remove" : "removing"} engine ${v}\n`);
        if (!dry) {
          rmSync(distDir(c, v), { recursive: true, force: true });
          const dir = join(c.cache, "engines", v);
          if (existsSync(dir) && readdirSync(dir).length === 0) rmSync(dir, { recursive: true });
        }
      }
      const kept = all.filter((v) => keep.has(v));
      if (out.stdout) writeResult({ ok: true, command: "engine prune", dryRun: dry, kept, ...(dry ? { wouldRemove: removed } : { removed }) });
      else process.stdout.write(`kept ${kept.join(", ") || "nothing"}\n`);
      return 0;
    }
    default:
      fail("usage: og engine install [<version>|latest|dev] [--json] | list | path [<version>] | prune [--keep <version>]... [--dry-run]");
  }
}

/** create's options that take a value (packages/create/bin/create.ts). */
const CREATE_VALUES = new Set(["--name", "--id", "--premise", "--form", "--genre", "--view", "--look", "--variant", "--platform", "--input", "--players", "--lang", "--music", "--engine"]);

function createSlug(name: string): string {
  return name.normalize("NFKD").replace(/[\u0300-\u036f]/g, "").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");
}

/** Matches packages/create/bin/create.ts target directory derivation when positional `dir` is omitted. */
export function resolveCreateDir(args: string[]): string {
  const positional = args.find((a, i) => !a.startsWith("-") && !CREATE_VALUES.has(args[i - 1] ?? ""));
  if (positional) return positional;
  const id = optValue(args, "--id");
  if (id) return id;
  const name = optValue(args, "--name");
  if (name) {
    const s = createSlug(name);
    if (s) return s;
  }
  return "origin-game";
}

export async function main(argv: string[]): Promise<number> {
  const out = reporterFor(argv);
  try {
    return await command(argv, out);
  } catch (e) {
    const err = asLauncherError(e);
    out.report({ event: "error", code: err.code, message: err.message, retryable: err.retryable });
    // The prose too, for a reader of stderr when the events went to stdout.
    if (out.stdout) {
      writeResult({ ok: false, error: err.message, code: err.code, retryable: err.retryable });
      note(err.message);
    }
    if (err.code === "internal" && e instanceof Error && e.stack) process.stderr.write(`${e.stack}\n`);
    return 1;
  }
}

async function command(argv: string[], out: { report: Report; stdout: boolean }): Promise<number> {
  const c = config();
  const [cmd, ...rest] = argv;
  if (cmd === "engine") return engineCommand(c, rest, out);
  if (cmd === "--launcher-version") {
    if (out.stdout) writeResult({ ok: true, launcherVersion: LAUNCHER_VERSION });
    else process.stdout.write(`og launcher ${LAUNCHER_VERSION}\n`);
    return 0;
  }
  const isTopHelpOrVersion = cmd === "--help" || cmd === "-h" || cmd === "help" || cmd === "--version" || cmd === "-V" || cmd === undefined;
  const isSubHelp = !isTopHelpOrVersion && (rest.includes("--help") || rest.includes("-h"));
  if (isTopHelpOrVersion || (isSubHelp && !installed(c).length)) {
    const cached = installed(c);
    if (cached.length > 0) {
      const root = projectOf(rest, process.cwd(), cmd);
      const pinned = root ? pinOf(root) : undefined;
      const localVersion = pinned ? (cached.includes(pinned) ? pinned : undefined) : cached[0];
      if (localVersion) {
        const dist = join(c.cache, "engines", localVersion, c.target);
        if (root) linkEngine(root, dist);
        return exec(dist, argv);
      }
    }
    if (cmd === "--version" || cmd === "-V") {
      if (out.stdout) writeResult({ ok: true, launcherVersion: LAUNCHER_VERSION, installed: [] });
      else process.stdout.write(`og launcher ${LAUNCHER_VERSION} (no engine installed; run \`og engine install dev\`)\n`);
      return 0;
    }
    const usage = [
      `og launcher ${LAUNCHER_VERSION} (no engine installed in ${c.cache})`,
      "usage: og <command> [args...]",
      "",
      "commands:",
      "  create [dir] [--name <name>] [--engine <v>]  Create a new Origin Engine project",
      "  check / cook / dev / run / test / build      Check, cook, run, test or build a project",
      "  probe / inspect / render / api               Inspect, probe, render or look up engine APIs",
      "  upgrade [project] [--to <v>]                 Upgrade a project's pinned engine version",
      "  engine install|list|path|prune               Manage cached engine distributions",
      "",
      "<v> is a version, dev (the newest build, the default) or latest (the newest signed release).",
      "Run `og engine install dev` to download an engine, or `og create` to start a project.",
    ].join("\n");
    if (out.stdout) writeResult({ ok: true, launcherVersion: LAUNCHER_VERSION, installed: [], usage });
    else process.stdout.write(`${usage}\n`);
    return 0;
  }
  if (cmd === "create") {
    const v = await resolveVersion(c, optValue(rest, "--engine") ?? (process.env.OG_ENGINE_VERSION || "dev"), out.report);
    const dist = await install(c, v, out.report);
    const args = without(rest, "--engine");
    const create = join(dist, "create", "bin", "create.ts");
    const wantJson = args.includes("--json");
    const r = spawnSync("bun", [create, ...args], {
      stdio: wantJson ? ["inherit", "pipe", "inherit"] : "inherit",
      encoding: wantJson ? "utf8" : undefined,
      env: { ...process.env, OG_ENGINE_PACKAGE: join(dist, "engine") },
    });
    if (wantJson && typeof r.stdout === "string" && r.stdout.length > 0) process.stdout.write(r.stdout);
    if (r.error) fail(`cannot start bun (${r.error.message}); the engine runs on bun: https://bun.sh`, "internal");
    if (r.status !== 0) return r.status ?? 1;
    let reportedDir: string | undefined;
    if (wantJson && typeof r.stdout === "string") {
      for (const line of r.stdout.split("\n").reverse()) {
        const trimmed = line.trim();
        if (!trimmed.startsWith("{")) continue;
        try {
          const parsed = JSON.parse(trimmed) as { projectDir?: unknown; dir?: unknown };
          if (typeof parsed.projectDir === "string" && parsed.projectDir.length > 0) {
            reportedDir = parsed.projectDir;
            break;
          }
          if (typeof parsed.dir === "string" && parsed.dir.length > 0) {
            reportedDir = parsed.dir;
            break;
          }
        } catch {}
      }
    }
    const dir = reportedDir ?? resolveCreateDir(args);
    const root = projectRoot(resolve(dir));
    if (root) linkEngine(root, dist);
    return 0;
  }
  if (cmd === "upgrade") {
    // The target version's og does the upgrade: its changelog knows every version up to it.
    const root = projectOf(rest, process.cwd(), cmd);
    if (root) pinOf(root);
    const v = await resolveVersion(c, optValue(rest, "--to") ?? "dev", out.report);
    const dist = await install(c, v, out.report);
    const status = exec(dist, ["upgrade", ...without(rest, "--to"), "--to", v]);
    if ((status === 0 || status === 3) && root && pinOf(root) === v) linkEngine(root, dist);
    return status;
  }
  const root = projectOf(rest, process.cwd(), cmd);
  const v = await versionFor(c, root, out.report);
  const dist = await install(c, v, out.report);
  if (root) linkEngine(root, dist);
  return exec(dist, argv);
}

if (import.meta.main) process.exit(await main(process.argv.slice(2)));
