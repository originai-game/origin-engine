// `og dev` / `og dev --web` game server runner:
// Starts a project's `server/main.ts` on Bun with `.og/dev/server.sqlite`,
// prints a `server_ready` JSON handshake line with the dynamic port, and
// hot-reloads handler edits under `server/` and `schemas/` in place without
// dropping DB connections or WebSockets.
//
//   bun src/node/dev-server.ts --project <dir> --entry <server/main.ts>
//       [--port 0] [--host 127.0.0.1] [--db <file>] [--reset-db] [--allow-data-loss] [--json]

import { existsSync, lstatSync, mkdirSync, readdirSync, rmSync } from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";
import { pathToFileURL } from "node:url";
import { type GameServerDef, type RunningGameServer, startGameServer } from "../server/index.ts";
import { watchDirs } from "./watch.ts";

function arg(name: string): string | undefined {
  const i = process.argv.indexOf(name);
  return i >= 0 ? process.argv[i + 1] : undefined;
}
function hasFlag(name: string): boolean {
  return process.argv.includes(name);
}

const project = resolve(arg("--project") ?? ".");
const entry = resolve(project, arg("--entry") ?? "server/main.ts");
const port = Number(arg("--port") ?? 0);
const host = arg("--host") ?? "127.0.0.1";
const dbPath = resolve(project, arg("--db") ?? join(".og", "dev", "server.sqlite"));
const secretFile = join(project, ".og", "dev", "server.secret");
const resetDb = hasFlag("--reset-db");
const allowDataLoss = hasFlag("--allow-data-loss");
const asJson = hasFlag("--json");

if (resetDb) {
  for (const suffix of ["", "-wal", "-shm"]) {
    rmSync(`${dbPath}${suffix}`, { force: true });
  }
}

mkdirSync(dirname(dbPath), { recursive: true });

function emit(event: Record<string, unknown>, prose?: string): void {
  if (asJson || event["event"] === "server_ready") {
    process.stdout.write(`${JSON.stringify(event)}\n`);
  } else if (prose) {
    process.stderr.write(`${prose}\n`);
  }
}

function stamps(dir: string, into = new Map<string, string>(), base = project): Map<string, string> {
  if (!existsSync(dir)) return into;
  let entries: string[];
  try {
    entries = readdirSync(dir);
  } catch {
    return into;
  }
  for (const name of entries) {
    if (name.startsWith(".") || name === "node_modules") continue;
    const p = join(dir, name);
    let s: ReturnType<typeof lstatSync>;
    try {
      s = lstatSync(p);
    } catch {
      continue;
    }
    if (s.isSymbolicLink()) continue;
    if (s.isDirectory()) stamps(p, into, base);
    else if (/\.(ts|tsx|js|mjs|json)$/.test(name)) {
      into.set(relative(base, p).split(sep).join("/"), `${s.size}:${Math.floor(s.mtimeMs)}`);
    }
  }
  return into;
}

function watchSnapshot(): Map<string, string> {
  const m = new Map<string, string>();
  stamps(dirname(entry), m);
  stamps(join(project, "schemas"), m);
  stamps(join(project, "src", "schema"), m);
  return m;
}

function diffStamps(before: Map<string, string>, now: Map<string, string>): string[] {
  const out: string[] = [];
  for (const [k, v] of now) {
    if (before.get(k) !== v) out.push(k);
  }
  for (const k of before.keys()) {
    if (!now.has(k)) out.push(k);
  }
  return out.sort();
}

declare const Bun: {
  build(options: {
    entrypoints: string[];
    target?: "bun" | "browser" | "node";
    format?: "esm" | "cjs" | "iife";
    external?: string[];
  }): Promise<{
    success: boolean;
    outputs: Array<{ text(): Promise<string> }>;
    logs: Array<{ message?: string }>;
  }>;
};

let loadSeq = 0;
let lastBundleFile: string | null = null;

async function loadServerDef(): Promise<GameServerDef> {
  loadSeq++;
  const built = await Bun.build({
    entrypoints: [entry],
    target: "bun",
    format: "esm",
    external: ["bun:sqlite", "@origingame/engine", "@origingame/engine/*"],
  });
  if (!built.success || built.outputs.length === 0) {
    const details = built.logs.map((l) => l.message ?? String(l)).join("\n") || "bundle failed";
    throw new Error(`${relative(project, entry)}: ${details}`);
  }
  const code = await built.outputs[0]!.text();
  const bundleDir = join(project, ".og", "dev");
  mkdirSync(bundleDir, { recursive: true });
  const bundleFile = join(bundleDir, `.server-${process.pid}-${loadSeq}.mjs`);
  const { writeFileSync } = await import("node:fs");
  writeFileSync(bundleFile, code);
  const prev = lastBundleFile;
  lastBundleFile = bundleFile;
  try {
    const mod = (await import(pathToFileURL(bundleFile).href)) as { default?: unknown };
    const def = mod.default as Partial<GameServerDef> | undefined;
    if (!def || def.$ogKind !== "game-server") {
      throw new Error(`${relative(project, entry)}: default export must be defineServer({...})`);
    }
    return def as GameServerDef;
  } finally {
    if (prev && prev !== bundleFile) rmSync(prev, { force: true });
  }
}

let running: RunningGameServer;
try {
  const def = await loadServerDef();
  running = await startGameServer({
    server: def,
    port,
    host,
    dbPath,
    allowDataLoss,
    auth: {
      mode: "standalone",
      secretFile,
      dev: true,
    },
  });
  emit(
    {
      event: "server_ready",
      url: running.url,
      port: running.port,
      db: running.driver.kind,
      dbPath,
    },
    `[server] ready at ${running.url}/_server (sqlite: ${relative(project, dbPath)})`,
  );
} catch (err) {
  const msg = err instanceof Error ? err.message : String(err);
  emit({ event: "server_error", error: msg, fatal: true }, `[server] failed to start: ${msg}`);
  process.exit(1);
}

let seen = watchSnapshot();
let reloading = false;
let pendingEdits: string[] = [];

async function doReload(edits: string[]): Promise<void> {
  if (reloading) {
    pendingEdits.push(...edits);
    return;
  }
  reloading = true;
  let current = edits;
  try {
    while (current.length > 0) {
      const t0 = performance.now();
      try {
        const next = await loadServerDef();
        await running.reload(next, { allowDataLoss });
        const ms = Math.round((performance.now() - t0) * 10) / 10;
        emit(
          { event: "server_reload", ok: true, ms, edits: current },
          `[server] reloaded (${current.join(", ")}) in ${ms} ms`,
        );
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        emit(
          { event: "server_error", ok: false, error: msg, edits: current },
          `[server] reload failed (${current.join(", ")}): ${msg}`,
        );
      }
      current = pendingEdits.splice(0);
    }
  } finally {
    reloading = false;
  }
}

const watchRoots = [project];
const entryDir = dirname(entry);
if (!entryDir.startsWith(project + sep) && entryDir !== project) watchRoots.push(entryDir);
const stopWatch = watchDirs(watchRoots, () => {
  const now = watchSnapshot();
  const edits = diffStamps(seen, now);
  if (edits.length > 0) {
    seen = now;
    void doReload(edits);
  }
}, { debounceMs: 40 });

let shuttingDown = false;
async function shutdown(): Promise<void> {
  if (shuttingDown) return;
  shuttingDown = true;
  stopWatch();
  try {
    await running.stop();
  } catch {
    /* ignore */
  }
  if (lastBundleFile) rmSync(lastBundleFile, { force: true });
  process.exit(0);
}

process.on("SIGINT", () => void shutdown());
process.on("SIGTERM", () => void shutdown());
