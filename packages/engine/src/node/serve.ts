// `og serve [dist|project]`: standalone self-hosted production server.
// Serves the built web game (with COOP/COEP/CORP and cache headers) and its
// game server under same-origin `/_server/*` in one Bun process, using either
// built-in SQLite WAL or built-in PostgreSQL (`--database-url` / `OG_DATABASE_URL`).
//
//   bun src/node/serve.ts --dir <dist> [--server <server.js>] [--port 8080] [--host 0.0.0.0]
//       [--db <server.sqlite>] [--database-url <postgres://...>]
//       [--auth standalone|hs256|jwks] [--secret-file <f>] [--jwks <url>]
//       [--audience <game>] [--issuer <iss>] [--world-secret-file <f>]
//       [--allow-data-loss] [--dev]

import { existsSync, readFileSync, realpathSync, statSync } from "node:fs";
import { join, resolve, sep } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import {
  type AuthMode,
  type GameServerDef,
  loadOrCreateSecret,
  startGameServer,
} from "../server/index.ts";

declare const Bun: {
  file(path: string): Blob;
  serve(options: {
    port: number;
    hostname: string;
    fetch(req: Request): Response | Promise<Response>;
  }): { readonly port: number; stop(closeActiveConnections?: boolean): void };
};

const BACKEND_ONLY_FLAGS = [
  "--db",
  "--database-url",
  "--auth",
  "--secret-file",
  "--jwks",
  "--audience",
  "--issuer",
  "--world-secret-file",
  "--allow-data-loss",
  "--dev",
] as const;

function arg(name: string): string | undefined {
  const i = process.argv.indexOf(name);
  return i >= 0 ? process.argv[i + 1] : undefined;
}
function hasFlag(name: string): boolean {
  return process.argv.includes(name);
}

const MIME: Record<string, string> = {
  html: "text/html; charset=utf-8",
  js: "text/javascript; charset=utf-8",
  mjs: "text/javascript; charset=utf-8",
  css: "text/css; charset=utf-8",
  wasm: "application/wasm",
  json: "application/json; charset=utf-8",
  webmanifest: "application/manifest+json; charset=utf-8",
  png: "image/png",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  webp: "image/webp",
  svg: "image/svg+xml",
  ico: "image/x-icon",
  ogb: "application/octet-stream",
  ktx2: "application/octet-stream",
  qoa: "application/octet-stream",
  woff2: "font/woff2",
  ttf: "font/ttf",
  map: "application/json; charset=utf-8",
};

function parseIsolationHeaders(text: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const raw of text.split("\n")) {
    const line = raw.trim();
    const m = /^(Cross-Origin-Opener-Policy|Cross-Origin-Embedder-Policy|Cross-Origin-Resource-Policy)\s*:\s*(.+)$/i.exec(line);
    if (m) out[m[1]!.toLowerCase()] = m[2]!.trim();
  }
  return out;
}

/**
 * Confines a static HTTP request pathname strictly within `rootRealDir`,
 * rejecting traversal, backslashes, NUL bytes, hidden files, symlinks
 * escaping `rootRealDir`, and server/database/secret artifacts.
 */
export function resolveConfinedStaticPath(
  rootRealDir: string,
  pathname: string,
): { readonly status: 200; readonly path: string; readonly rel: string } | { readonly status: 400 | 404 } {
  let decoded: string;
  try {
    decoded = decodeURIComponent(pathname);
  } catch {
    return { status: 400 };
  }
  if (decoded.includes("\0") || decoded.includes("\\")) {
    return { status: 400 };
  }
  let rel = decoded.replace(/^\/+/, "");
  if (rel === "" || rel.endsWith("/")) rel = `${rel}index.html`;
  const segments = rel.split("/");
  for (const seg of segments) {
    if (seg === "" || seg === "." || seg === ".." || seg.startsWith(".")) {
      return { status: 404 };
    }
  }
  const lower = rel.toLowerCase();
  if (
    lower === "server" ||
    lower === "server.js" ||
    lower.startsWith("server/") ||
    lower === "sourcemaps" ||
    lower.startsWith("sourcemaps/") ||
    lower.endsWith(".sqlite") ||
    lower.endsWith(".sqlite-wal") ||
    lower.endsWith(".sqlite-shm") ||
    lower.endsWith(".secret")
  ) {
    return { status: 404 };
  }
  const candidate = resolve(rootRealDir, rel);
  const rootPrefix = rootRealDir.endsWith(sep) ? rootRealDir : `${rootRealDir}${sep}`;
  if (!candidate.startsWith(rootPrefix)) {
    return { status: 404 };
  }
  let realTarget: string;
  try {
    realTarget = realpathSync(candidate);
  } catch {
    return { status: 404 };
  }
  if (!realTarget.startsWith(rootPrefix)) {
    return { status: 404 };
  }
  try {
    if (!statSync(realTarget).isFile()) return { status: 404 };
  } catch {
    return { status: 404 };
  }
  return { status: 200, path: realTarget, rel };
}

async function main(): Promise<void> {
  const explicitDir = arg("--dir");
  const explicitServer = arg("--server");
  const dir = explicitDir ? resolve(explicitDir) : explicitServer ? null : resolve("dist");
  const stateDir = dir ?? process.cwd();
  const serverEntry = explicitServer
    ? resolve(explicitServer)
    : dir && existsSync(join(dir, "server", "server.js"))
      ? join(dir, "server", "server.js")
      : dir && existsSync(join(dir, "server.js"))
        ? join(dir, "server.js")
        : null;

  if (explicitServer && (!serverEntry || !existsSync(serverEntry))) {
    process.stderr.write(`og serve: server entry not found: ${serverEntry}\n`);
    process.exit(1);
  }

  const port = Number(arg("--port") ?? process.env["PORT"] ?? 8080);
  if (!Number.isInteger(port) || port < 0 || port > 65535) {
    process.stderr.write(`og serve: --port must be an integer between 0 and 65535 (got '${arg("--port") ?? process.env["PORT"]}')\n`);
    process.exit(2);
  }
  const host = arg("--host") ?? "0.0.0.0";

  const hasStatic = dir !== null && existsSync(join(dir, "index.html"));
  const realDir = hasStatic && dir !== null ? realpathSync(dir) : null;
  const isolationHeaders: Record<string, string> = dir !== null && existsSync(join(dir, "_headers"))
    ? parseIsolationHeaders(readFileSync(join(dir, "_headers"), "utf8"))
    : {
        "cross-origin-opener-policy": "same-origin",
        "cross-origin-embedder-policy": "require-corp",
        "cross-origin-resource-policy": "same-origin",
      };

  function serveStatic(req: Request): Response {
    if (!hasStatic || !realDir) return new Response("not found", { status: 404 });
    if (req.method !== "GET" && req.method !== "HEAD") {
      return new Response("method not allowed", { status: 405 });
    }
    const url = new URL(req.url);
    const resolved = resolveConfinedStaticPath(realDir, url.pathname);
    if (resolved.status !== 200) {
      return new Response(resolved.status === 400 ? "bad request" : "not found", { status: resolved.status });
    }
    const { path: target, rel } = resolved;
    const ext = rel.slice(rel.lastIndexOf(".") + 1).toLowerCase();
    const isHashed = /\.[0-9a-f]{12}\.[a-z0-9]+$/i.test(rel);
    const headers: Record<string, string> = {
      "content-type": MIME[ext] ?? "application/octet-stream",
      "cache-control": isHashed ? "public, max-age=31536000, immutable" : "no-cache",
      ...isolationHeaders,
    };
    return new Response(req.method === "HEAD" ? null : Bun.file(target), { headers });
  }

  if (!serverEntry) {
    if (!hasStatic) {
      process.stderr.write(`og serve: no built server or index.html found under ${dir ?? stateDir} (run \`og build\` first or pass --server <file>)\n`);
      process.exit(1);
    }
    const rejected = BACKEND_ONLY_FLAGS.filter((flag) => hasFlag(flag));
    if (rejected.length > 0) {
      process.stderr.write(`og serve: ${rejected.join(", ")} require a server entry (none found under ${dir})\n`);
      process.exit(2);
    }
    const staticServer = Bun.serve({
      port,
      hostname: host,
      fetch: serveStatic,
    });
    const url = `http://${host === "0.0.0.0" ? "127.0.0.1" : host}:${staticServer.port}/`;
    if (hasFlag("--json")) {
      process.stdout.write(`${JSON.stringify({ event: "listening", url, port: staticServer.port, server: false, auth: "none" })}\n`);
    } else {
      process.stdout.write(`og serve: ${url} (static)\n`);
    }
    let stopping = false;
    const shutdown = (): void => {
      if (stopping) return;
      stopping = true;
      staticServer.stop(true);
      process.exit(0);
    };
    process.on("SIGINT", shutdown);
    process.on("SIGTERM", shutdown);
  } else {
    const databaseUrl = arg("--database-url") ?? process.env["OG_DATABASE_URL"];
    const dbPath = resolve(arg("--db") ?? join(stateDir, "server.sqlite"));
    const authMode = (arg("--auth") ?? "standalone") as AuthMode;
    if (authMode !== "standalone" && authMode !== "hs256" && authMode !== "jwks") {
      process.stderr.write(`og serve: --auth must be standalone, hs256, or jwks (got '${authMode}')\n`);
      process.exit(2);
    }
    const secretFile = arg("--secret-file") ?? (authMode === "standalone" ? join(stateDir, "server.secret") : undefined);
    const jwksUrl = arg("--jwks");
    const audience = arg("--audience");
    const issuer = arg("--issuer");
    const worldSecretFile = arg("--world-secret-file");
    const allowDataLoss = hasFlag("--allow-data-loss");
    const dev = hasFlag("--dev");

    const mod = (await import(pathToFileURL(serverEntry).href)) as { default?: unknown };
    const def = mod.default as Partial<GameServerDef> | undefined;
    if (!def || def.$ogKind !== "game-server") {
      process.stderr.write(`og serve: ${serverEntry} default export must be defineServer({...})\n`);
      process.exit(1);
    }

    const worldSecret = worldSecretFile ? loadOrCreateSecret(resolve(worldSecretFile)) : undefined;

    const running = await startGameServer({
      server: def as GameServerDef,
      port,
      host,
      ...(databaseUrl ? { databaseUrl } : { dbPath }),
      allowDataLoss,
      auth: {
        mode: authMode,
        ...(secretFile ? { secretFile } : {}),
        ...(jwksUrl ? { jwksUrl } : {}),
        ...(audience ? { audience } : {}),
        ...(issuer ? { issuer } : {}),
        dev,
      },
      ...(worldSecret ? { worldSecret } : {}),
      fallbackFetch: serveStatic,
    });

    const url = `http://${host === "0.0.0.0" ? "127.0.0.1" : host}:${running.port}/`;
    if (hasFlag("--json")) {
      process.stdout.write(`${JSON.stringify({ event: "listening", url, port: running.port, server: true, auth: running.auth.mode })}\n`);
    } else {
      process.stdout.write(`og serve: ${url} (api: /_server, db: ${running.driver.kind}, auth: ${running.auth.mode})\n`);
    }

    let stopping = false;
    async function shutdown(): Promise<void> {
      if (stopping) return;
      stopping = true;
      await running.stop();
      process.exit(0);
    }
    process.on("SIGINT", () => void shutdown());
    process.on("SIGTERM", () => void shutdown());
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  void main();
}
