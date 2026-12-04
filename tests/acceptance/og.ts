// The engine the acceptance games run on (tests/acceptance/run.ts and
// frames.ts): a release's, installed from its archives as an author installs
// it (the launcher's installer, then `og engine install <v>`: the install
// test's path, tests/install/run.ts step 1), or a given og with the caller's
// environment (a checkout's dev engine, with OG_ENGINE_PACKAGE).
//
//   --from <dist/release/<v>> --version <v> [--pubkey <key>]   the release
//   --og <path>                                                 a given og
import { spawnSync, type SpawnSyncReturns } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";

export const REPO = resolve(import.meta.dir, "..", "..");
const TRIPLES: Record<string, string> = { "linux-x64": "x86_64-unknown-linux-gnu", "darwin-arm64": "aarch64-apple-darwin", "win32-x64": "x86_64-pc-windows-msvc" };

export interface Engine {
  /** The command that runs og. */
  readonly og: string[];
  readonly version: string;
  /** The engine package games link to (the dist's engine/, or OG_ENGINE_PACKAGE). */
  readonly enginePkg: string;
  /** A fresh directory for the run's games. */
  readonly work: string;
  readonly env: NodeJS.ProcessEnv;
  readonly release: boolean;
  /** The archives directory (--from), for a release. */
  readonly from?: string;
}

export const log = (s: string) => process.stdout.write(`[acceptance] ${s}\n`);

export function run(engine: Pick<Engine, "env">, cmd: string[], cwd: string, opts: { env?: NodeJS.ProcessEnv; allowFail?: boolean; timeoutMs?: number } = {}): SpawnSyncReturns<string> {
  log(`   $ ${cmd.join(" ")}`);
  const r = spawnSync(cmd[0]!, cmd.slice(1), { cwd, env: { ...engine.env, ...opts.env }, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], timeout: opts.timeoutMs ?? 30 * 60_000, maxBuffer: 256 << 20 });
  if (r.error) throw new Error(`${cmd[0]} did not start: ${r.error.message}`);
  if (r.status !== 0 && !opts.allowFail) throw new Error(`\`${cmd.join(" ")}\` exited ${r.status}\n--- stdout\n${r.stdout.slice(-3000)}\n--- stderr\n${r.stderr.slice(-3000)}`);
  return r;
}

export function engineFromArgs(args: string[], purpose: string): Engine {
  const opt = (name: string) => {
    const i = args.indexOf(name);
    return i >= 0 ? args[i + 1] : undefined;
  };
  const work = mkdtempSync(join(tmpdir(), `og-${purpose}-`));
  const given = opt("--og");
  if (given) {
    // The games live in the work directory, so a relative OG_ENGINE_PACKAGE is made absolute.
    const enginePkg = resolve(process.env.OG_ENGINE_PACKAGE ?? join(REPO, "packages", "engine"));
    const env = { ...process.env, CI: "1", OG_ENGINE_PACKAGE: enginePkg };
    const og = [resolve(given)];
    const printed = run({ env }, [...og, "--version"], work).stdout;
    const version = /^og (\d+\.\d+\.\d+)/m.exec(printed)?.[1];
    if (!version) throw new Error(`og --version printed ${JSON.stringify(printed)}`);
    return { og, version, enginePkg, work, env, release: false };
  }
  const from = opt("--from") && resolve(opt("--from")!);
  const version = opt("--version");
  if (!from || !version || !/^\d+\.\d+\.\d+$/.test(version)) throw new Error("give --from <dist/release/<v>> --version <x.y.z>, or --og <path>");
  const platform = `${process.platform}-${process.arch}`;
  const triple = TRIPLES[platform];
  if (!triple) throw new Error(`the engine ships no archive for ${platform}`);
  // No checkout overrides: the launcher's home, cache and channel (the parent of --from, as /downloads/engine/ holds <version>/).
  const env: NodeJS.ProcessEnv = { ...process.env, CI: "1", ORIGIN_HOME: join(work, "home"), ORIGIN_ENGINE_CACHE: join(work, "cache"), ORIGIN_ENGINE_DOWNLOADS: dirname(from) };
  for (const k of ["OG_BIN", "OG_ENGINE_PACKAGE", "OG_NATIVE_ADDON", "ORIGIN_OG_BIN", "OG_TSRS", "CARGO_TARGET_DIR", "OG_ENGINE_VERSION", "ORIGIN_ENGINE_PUBKEY"]) delete env[k];
  if (opt("--pubkey")) env.ORIGIN_ENGINE_PUBKEY = opt("--pubkey");
  const windows = process.platform === "win32";
  run({ env }, ["bun", join(REPO, "packages", "launcher", "build.ts"), work], work);
  run({ env }, windows ? ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", join(work, "install.ps1")] : ["sh", join(work, "install.sh")], work);
  const og = windows ? ["cmd", "/c", join(work, "home", "bin", "og.cmd")] : [join(work, "home", "bin", "og")];
  run({ env }, [...og, "engine", "install", version], work);
  const enginePkg = join(work, "cache", "engines", version, triple, "engine");
  if (!existsSync(enginePkg)) throw new Error(`og engine install ${version} left no ${enginePkg}`);
  return { og, version, enginePkg, work, env, release: true, from };
}

/** A copy of a repository project in the work directory, pinned to the engine's version; build output left behind. */
export function copyGame(engine: Engine, source: string, name = basename(source)): string {
  const game = join(engine.work, name);
  const skip = new Set(["node_modules", "cooked", "og-out", "dist", ".og"]);
  cpSync(source, game, { recursive: true, filter: (p) => !skip.has(basename(p)) || p === source });
  writeFileSync(join(game, "og-project.json"), `${JSON.stringify({ engine: engine.version }, null, 2)}\n`);
  return game;
}

/** The platformer (tests/acceptance/platformer) copied, with its art written. */
export function platformer(engine: Engine): string {
  const game = copyGame(engine, join(REPO, "tests", "acceptance", "platformer"));
  run(engine, ["bun", join(game, "art.ts"), game], game);
  mkdirSync(join(game, "og-out"), { recursive: true });
  return game;
}
