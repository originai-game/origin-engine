// `og dev --web`: a game project's development web build, served with every edit shown live in
// the open page (the web half of `og dev`; the UI gallery's live edits, for any project).
//
//   bun src/node/dev-web.ts --project <dir> --entry <src/main.ts> [--port P] [--host H]
//                           [--og <og binary>]
//
// og-cli's `og dev --web` runs it. The page is a development build (`webBuild`, `live`): the
// inspector (F1, gizmos), Tune, Pause and Step and every probe member, the engine running in the
// viewer's browser (WebGPU), so the serving machine needs no GPU. One long-running
// `og cook --watch` cooks only what each asset or UI edit changed; this server tells the page
// which cooked files changed and the page applies them in place (`devFiles`: the world, the code
// and the UI kept). A change under src/ bundles the game's own code alone (build.ts `web-code`,
// tens of milliseconds) and the page swaps it in (`devCode`: snapshot, swap, restore). Only a
// cold restart (project/module/schema/helper inputs changed, or the first build) reloads the page.
//
// Every URL the page uses is relative, so it may be served under a prefix (a proxy's ticket
// path). The server's own routes are under `_dev/`:
//   GET  _dev/status   {ready, build, error, last?: {kind, ms, at, steps}}
//   GET  _dev/files?f=cooked/<path>&f=…  a change's cooked files in one framed response
//   WS   _dev/socket   text JSON, each message under 1 MiB (the page fetches file bytes over HTTP):
//     server→page  {type:"hello", build, seq}             on connect; a new build: the page reloads
//                  {type:"files", seq, files:[{path, hash}], edits, steps}
//                  {type:"code", seq, url, hash, edits, steps}
//                  {type:"reload", build}                 a cold restart finished
//                  {type:"error", error, edits}           a cook or bundle failed (null: cleared)
//     page→server  {type:"hello", build, seq}             the build and the last change it applied
//                  {type:"applied", seq, kind, ok, ms, steps, error?}
//   GET  cooked/<path> the project's live cooked bundle; any other path: the build's files.
// Every response is no-store; the build has no service worker.

import { existsSync, lstatSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { dirname, join, relative, resolve, sep } from "node:path";
import { bundleGame } from "./build.ts";
import { readProject } from "./project.ts";
import { watchDirs } from "./watch.ts";
import { settingsOf, webBuild } from "./web-build.ts";
import { checkFrame, measureFrame, type UiCell, type UiFrameSnapshot } from "./ui-check.ts";

interface Socket {
  send(data: string | Uint8Array): void;
  close(code?: number, reason?: string): void;
  data: { kind: "dev"; seq: number } | { kind: "probe" } | { kind: "server"; search: string; upstream: WebSocket | null; queue: Array<string | Uint8Array> };
}
declare const Bun: {
  spawn(cmd: string[], o: { cwd: string; stdout: "pipe"; stderr: "pipe"; env: Record<string, string | undefined> }): { exited: Promise<number>; kill(): void; stdout: ReadableStream<Uint8Array>; stderr: ReadableStream<Uint8Array> };
  file(path: string): Blob;
  serve(o: {
    port: number;
    hostname: string;
    idleTimeout: number;
    fetch(req: Request, server: { upgrade(req: Request, o: { data: Socket["data"] }): boolean }): Response | undefined | Promise<Response | undefined>;
    websocket: { open(ws: Socket): void; message(ws: Socket, text: string | Uint8Array): void; close(ws: Socket): void };
  }): { port: number };
};

const here = dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1"));
function arg(name: string): string | undefined {
  const i = process.argv.indexOf(name);
  return i >= 0 ? process.argv[i + 1] : undefined;
}
const project = resolve(arg("--project") ?? ".");
let entry = resolve(project, arg("--entry") ?? "src/main.ts");
const port = Number(arg("--port") ?? process.env.PORT ?? 47810);
const host = arg("--host") ?? "127.0.0.1";
const og = arg("--og") ?? "og";
const hostOriginRaw = arg("--host-origin");
let hostOrigin: string | null = null;
if (hostOriginRaw !== undefined) {
  const normalized = hostOriginRaw.trim().replace(/\/+$/, "");
  if (!normalized || normalized === "*") {
    console.error("og dev --web: --host-origin must be an http:// or https:// origin (never *)");
    process.exit(2);
  }
  try {
    const parsed = new URL(normalized);
    if ((parsed.protocol !== "http:" && parsed.protocol !== "https:") || parsed.origin !== normalized) {
      throw new Error("not a plain origin");
    }
    hostOrigin = parsed.origin;
  } catch {
    console.error(`og dev --web: invalid --host-origin ${JSON.stringify(hostOriginRaw)}; expected http(s)://host[:port]`);
    process.exit(2);
  }
}
const resetDb = process.argv.includes("--reset-db");
const allowDataLoss = process.argv.includes("--allow-data-loss");
const workbench = process.argv.includes("--workbench");
const out = join(project, "og-out", "dev-web");
const codeDir = join(out, "_dev");
const cookedDir = join(project, "cooked");

function stat(path: string): ReturnType<typeof statSync> | undefined {
  try {
    return statSync(path);
  } catch {
    return undefined;
  }
}
/** Every file under `dir` by its size and mtime. */
function stamps(dir: string, into = new Map<string, string>(), base = dir, inputs = false): Map<string, string> {
  let entries: string[];
  try {
    entries = readdirSync(dir);
  } catch {
    return into;
  }
  for (const e of entries) {
    if (inputs && (e.startsWith(".") || ["node_modules", "target", "cooked", "og-out", "dist"].includes(e))) continue;
    const p = join(dir, e);
    let s: ReturnType<typeof lstatSync>;
    try { s = lstatSync(p); } catch { continue; }
    if (s.isSymbolicLink()) continue;
    if (s.isDirectory()) stamps(p, into, base, inputs);
    else into.set(relative(base, p).split(sep).join("/"), `${s.size}:${Math.floor(s.mtimeMs)}`);
  }
  return into;
}
const changed = (before: Map<string, string>, now: Map<string, string>) => [...now].filter(([k, v]) => before.get(k) !== v).map(([k]) => k);
const hashOf = (bytes: Uint8Array) => createHash("sha256").update(bytes).digest("hex").slice(0, 16);
const round = (ms: number) => Math.round(ms * 10) / 10;

// ── state ───────────────────────────────────────────────────────────────────

/** The build the page boots: it changes only on a cold restart (the page then reloads). */
let build = "";
let ready = false;
/** The current cook, bundle, check, or server error, null when the last of each succeeded. */
const errors: { cook: string | null; code: string | null; check: string | null; build: string | null; server: string | null } = { cook: null, code: null, check: null, build: null, server: null };
const errorText = () => [errors.build, errors.cook, errors.code, errors.check, errors.server].filter(Boolean).join("\n") || null;
let last: { kind: "files" | "code" | "reload"; ms: number; at: number; steps?: unknown } | null = null;

/** Every change since the build, numbered: a reconnecting page catches up from its last. */
let seq = 0;
/** Each cooked file's last change (its number and hash). */
const fileSeq = new Map<string, { seq: number; hash: string }>();
/** The latest code bundle. */
let code: { seq: number; url: string; hash: string; uiOnly: boolean } | null = null;
const sockets = new Set<Socket>();
const probeRequests = new Map<number, { client: Socket; page: Socket; id: unknown; timeout: ReturnType<typeof setTimeout> }>();
let probeSequence = 0;
function finishProbe(id: number, response: Record<string, unknown>): void {
  const pending = probeRequests.get(id);
  if (!pending) return;
  clearTimeout(pending.timeout);
  probeRequests.delete(id);
  send(pending.client, { ...response, jsonrpc: "2.0", id: pending.id });
}
function send(ws: Socket, message: unknown): void {
  ws.send(JSON.stringify(message));
}
function tell(message: unknown): void {
  const text = JSON.stringify(message);
  for (const ws of sockets) ws.send(text);
}
function tellError(edits: string[]): void {
  tell({ type: "error", error: errorText(), edits });
}

// ── the cold build ──────────────────────────────────────────────────────────

async function runOg(args: string[]): Promise<{ ok: boolean; out: string }> {
  const p = Bun.spawn([og, ...args], { cwd: project, stdout: "pipe", stderr: "pipe", env: process.env });
  const [o, e] = await Promise.all([new Response(p.stdout).text(), new Response(p.stderr).text()]);
  return { ok: (await p.exited) === 0, out: (o + e).trim() };
}

let devServerProc: { proc: { kill(): void; exited: Promise<number> }; entry: string } | null = null;
let serverUrl: string | null = null;

function stopDevServer(): void {
  devServerProc?.proc.kill();
  devServerProc = null;
  serverUrl = null;
}

async function ensureDevServer(serverEntry: string | undefined): Promise<void> {
  if (!serverEntry) {
    stopDevServer();
    errors.server = null;
    return;
  }
  const resolved = resolve(project, serverEntry);
  if (devServerProc && devServerProc.entry === resolved && serverUrl) return;
  stopDevServer();
  const cmd = [
    "bun",
    join(here, "dev-server.ts"),
    "--project",
    project,
    "--entry",
    resolved,
    "--port",
    "0",
    "--host",
    "127.0.0.1",
    "--json",
  ];
  if (resetDb) cmd.push("--reset-db");
  if (allowDataLoss) cmd.push("--allow-data-loss");
  const proc = Bun.spawn(cmd, { cwd: project, stdout: "pipe", stderr: "pipe", env: process.env });
  const me = { proc, entry: resolved };
  devServerProc = me;

  let resolveReady!: (url: string | null) => void;
  const readyPromise = new Promise<string | null>((r) => { resolveReady = r; });
  let settled = false;

  void (async () => {
    const decoder = new TextDecoder();
    let buffered = "";
    for await (const chunk of proc.stdout as unknown as AsyncIterable<Uint8Array>) {
      buffered += decoder.decode(chunk, { stream: true });
      let nl: number;
      while ((nl = buffered.indexOf("\n")) >= 0) {
        const line = buffered.slice(0, nl).trim();
        buffered = buffered.slice(nl + 1);
        if (!line || devServerProc !== me) continue;
        let ev: { event?: string; url?: string; error?: string; ms?: number; edits?: string[] };
        try {
          ev = JSON.parse(line);
        } catch {
          continue;
        }
        if (ev.event === "server_ready" && typeof ev.url === "string") {
          serverUrl = ev.url;
          errors.server = null;
          console.log(`og dev --web: game server ready at ${ev.url}/_server`);
          if (!settled) { settled = true; resolveReady(ev.url); }
        } else if (ev.event === "server_reload") {
          const had = errors.server !== null;
          errors.server = null;
          if (had) tellError(ev.edits ?? ["server/"]);
          console.log(`og dev --web: game server reloaded (${(ev.edits ?? []).join(", ")}) in ${ev.ms ?? 0} ms`);
        } else if (ev.event === "server_error") {
          errors.server = `server: ${ev.error ?? "unknown error"}`;
          console.error(errors.server);
          tellError(ev.edits ?? ["server/"]);
          if (!settled) { settled = true; resolveReady(null); }
        }
      }
    }
    if (!settled) { settled = true; resolveReady(null); }
  })();

  void (async () => {
    const err = await new Response(proc.stderr).text();
    if (devServerProc === me && err.trim()) console.error(err.trim());
  })();

  await readyPromise;
}

let codeCount = 0;
let building = false;
/** Cook, export the development build and start watching: the first build and every cold restart. */
async function coldBuild(): Promise<void> {
  if (building) return;
  building = true;
  // Snapshot BEFORE the build: an edit during an await must trigger another
  // pass, not be swallowed by a post-build snapshot of unchecked inputs.
  seenProject = projectInputs();
  seenSrc = codeInputs();
  const t0 = performance.now();
  ready = false;
  stopCooker();
  try {
    const settings = settingsOf(project);
    const checkedProject = readProject(project)!;
    entry = resolve(project, checkedProject.input.entry);
    await ensureDevServer(workbench ? undefined : checkedProject.input.server?.entry);
    const cooked = await runOg(["cook", project, ...(workbench ? ["--ui-only"] : [])]);
    if (!cooked.ok) {
      errors.build = `og cook: ${cooked.out}`;
      console.error(errors.build);
      tellError(["project.ts", "og-project.json"]);
      // The cook watches anyway: the next edit may fix it.
      startCooker();
      return;
    }
    const b = await webBuild(project, entry, out, false, settings, true);
    if (!b.ok) {
      errors.build = `og build: ${b.reason}`;
      console.error(errors.build);
      tellError(["project.ts", "og-project.json"]);
      startCooker();
      return;
    }
    errors.build = errors.cook = errors.code = errors.check = null;
    mkdirSync(codeDir, { recursive: true });
    // The page's live client and the gate: a development page plays at once.
    build = `${Date.now().toString(36)}`;
    const index = join(out, "index.html");
    const hostSnippet = hostOrigin ? `<script>window.__OG_STAGE_HOST__=${JSON.stringify(hostOrigin).replace(/</g, "\\u003c")};</script>\n` : "";
    let indexHtml = readFileSync(index, "utf8").replace(/"gate":"tap"/, '"gate":"none"');
    if (hostSnippet) {
      indexHtml = /<\/head>/i.test(indexHtml)
        ? indexHtml.replace(/<\/head>/i, `${hostSnippet}</head>`)
        : `${hostSnippet}${indexHtml}`;
    }
    writeFileSync(index, indexHtml.replace("</body>", `<meta name="og-dev-build" content="${build}">\n<script type="module" src="./_dev/client.js"></script>\n</body>`));
    writeFileSync(join(codeDir, "client.js"), readFileSync(join(here, "dev-web-client.js"), "utf8"));
    if (workbench) {
      writeFileSync(join(out, "canvas.html"), readFileSync(index, "utf8"));
      writeFileSync(index, readFileSync(join(here, "ui-workbench.html"), "utf8"));
    }
    seq = 0;
    fileSeq.clear();
    code = null;
    codeCount = 0;
    startCooker();
    ready = true;
    const ms = Math.round(performance.now() - t0);
    last = { kind: "reload", ms, at: Date.now() };
    console.log(`og dev --web: built ${relative(process.cwd(), out) || out} in ${ms} ms (build ${build})`);
    tell({ type: "reload", build });
  } catch (e) {
    errors.build = String(e);
    console.error(errors.build);
    tellError(["project.ts", "og-project.json"]);
  } finally {
    building = false;
  }
}

// ── assets: one long-running cook ───────────────────────────────────────────

let cooker: { proc: { kill(): void; exited: Promise<number> }; cooked: Map<string, string> } | null = null;
function stopCooker(): void {
  cooker?.proc.kill();
  cooker = null;
}
function startCooker(): void {
  stopCooker();
  const proc = Bun.spawn([og, "cook", project, "--watch", "--json", ...(workbench ? ["--ui-only"] : [])], { cwd: project, stdout: "pipe", stderr: "pipe", env: process.env });
  const me = { proc, cooked: stamps(cookedDir) };
  cooker = me;
  void (async () => {
    const decoder = new TextDecoder();
    let buffered = "";
    for await (const chunk of proc.stdout as unknown as AsyncIterable<Uint8Array>) {
      buffered += decoder.decode(chunk, { stream: true });
      let nl: number;
      while ((nl = buffered.indexOf("\n")) >= 0) {
        const line = buffered.slice(0, nl);
        buffered = buffered.slice(nl + 1);
        if (cooker !== me) return;
        let e: { event?: string; ok?: boolean; changed?: string[]; ms?: number; errors?: unknown[]; detectMs?: number; walkMs?: number; reportMs?: number };
        try {
          e = JSON.parse(line);
        } catch {
          continue;
        }
        if (e.event !== "cook") continue;
        const edits = (e.changed ?? []).map((p) => (p.startsWith(project) ? relative(project, p).split(sep).join("/") : /^([A-Za-z]:)?[\\/]/.test(p) ? p : `assets/${p}`));
        // Save to cooked: from the newest edited file's time.
        // (The cook names an asset relative to assets/, any other file by its absolute path.)
        const saved = Math.max(0, ...(e.changed ?? []).map((p) => stat(resolve(project, "assets", p))?.mtimeMs ?? 0));
        if (e.ok === false) {
          errors.cook = (e.errors ?? []).map(String).join("\n") || "og cook failed";
          console.error(`${edits.join(", ")}: ${errors.cook}`);
          tellError(edits);
          continue;
        }
        const st = performance.now();
        const now = stamps(cookedDir);
        const files = changed(me.cooked, now);
        me.cooked = now;
        const stampMs = round(performance.now() - st);
        const hadError = errors.cook !== null;
        errors.cook = null;
        if (hadError) tellError(edits);
        const steps = { saveToCookedMs: saved ? Math.max(0, Date.now() - saved) : null, detectMs: e.detectMs, walkMs: e.walkMs, cookMs: round(e.ms ?? 0), reportMs: e.reportMs, stampMs, savedAt: saved || null };
        sendFiles(files, edits, steps);
        console.log(`${edits.join(", ")}: cooked ${files.length} file(s) in ${steps.cookMs} ms (save to cooked ${steps.saveToCookedMs} ms)`);
      }
    }
  })();
  void (async () => {
    const err = await new Response(proc.stderr).text();
    if (cooker === me && err.trim()) console.error(err.trim());
  })();
}

function sendFiles(files: string[], edits: string[], steps: unknown): void {
  if (!files.length) return;
  seq++;
  const listed = files.map((f) => {
    const hash = hashOf(new Uint8Array(readFileSync(join(cookedDir, f))));
    fileSeq.set(f, { seq, hash });
    return { path: `cooked/${f}`, hash };
  });
  tell({ type: "files", seq, files: listed, edits, steps });
}

// Source edits are serialized against each other and the cook watcher. The
// binary owns AST/provenance/validation/locked writes; TS owns the dev loop.
let editing = false;
let editQueue = Promise.resolve();
function sourceEdit(ws: Socket, message: Record<string, unknown>): void {
  editQueue = editQueue.then(async () => {
    const edit = message["edit"] as Record<string, unknown> | undefined;
    if (!ready || building || !edit || typeof edit !== "object" || Array.isArray(edit) || ["scene", "entity", "component", "field"].some(k => typeof edit[k] !== "string" || !edit[k]) || !("value" in edit) || Object.keys(edit).some(k => !["scene", "entity", "component", "field", "value"].includes(k))) {
      send(ws, { type: "edit_result", id: message["id"], ok: false, error: "send edit {scene, entity, component, field, value} after the dev server is ready; source paths/text are not accepted" });
      return;
    }
    editing = true;
    const previous = cooker;
    stopCooker();
    try {
      await previous?.proc.exited;
      const before = stamps(cookedDir);
      const start = performance.now();
      const proc = Bun.spawn([og, "set", "--project", project, "--json", "--", String(edit["scene"]), String(edit["entity"]), String(edit["component"]), String(edit["field"]), JSON.stringify(edit["value"])], { cwd: project, stdout: "pipe", stderr: "pipe", env: process.env });
      const [stdout, stderr, exit] = await Promise.all([new Response(proc.stdout).text(), new Response(proc.stderr).text(), proc.exited]);
      const result = JSON.parse(stdout) as Record<string, unknown>;
      if (result["event"] === "source_changed") {
        const event = { ...result, type: "source_changed" };
        tell(event);
        process.stdout.write(JSON.stringify(event) + "\n");
        const files = changed(before, stamps(cookedDir));
        sendFiles(files, [String(result["file"])], { cookMs: round(performance.now() - start) });
      }
      send(ws, { ...result, type: "edit_result", id: message["id"], ok: exit === 0, ...(exit !== 0 && !result["error"] ? { error: stderr } : {}) });
    } catch (error) {
      send(ws, { type: "edit_result", id: message["id"], ok: false, error: String(error) });
    } finally {
      editing = false;
      startCooker();
    }
  });
}

// ── code: the game's own bundle on each src/ edit ───────────────────────────

/** The type check of the latest src/ change, beside its bundle (it never holds a swap back); a newer one supersedes it. */
let checking = 0;
async function check(edits: string[]): Promise<void> {
  const n = ++checking;
  const r = await runOg(["check", project]);
  if (n !== checking) return;
  const was = errors.check;
  errors.check = r.ok ? null : `og check: ${r.out.slice(-8000)}`;
  if (errors.check !== was) tellError(edits);
  console.log(`${edits.join(", ")}: ${r.ok ? "check ok" : errors.check}`);
}

let seenSrc = new Map<string, string>();
function codeInputs(): Map<string, string> {
  return new Map([...stamps(project, new Map(), project, true)].filter(([p]) =>
    /\.[jt]sx?$/.test(p) && p !== "project.ts" && !p.startsWith("src/schema/") && !p.startsWith("server/") && !/(?:^|\/)(?:content)\//.test(p) && !p.endsWith(".strings.ts")));
}
function projectInputs(): Map<string, string> {
  return new Map([...stamps(project, new Map(), project, true)].filter(([p]) =>
    !p.startsWith("assets/") && !p.startsWith("server/") && !/(?:^|\/)content\//.test(p) && (p === "project.ts" || p.startsWith("src/schema/") || !/\.[jt]sx?$/.test(p))));
}
let seenProject = projectInputs();
let bundling = false;
let again = false;
async function bundleCode(edits: string[]): Promise<void> {
  if (bundling) {
    again = true;
    return;
  }
  bundling = true;
  try {
    do {
      again = false;
      const saved = Math.max(0, ...edits.map((p) => stat(join(project, p))?.mtimeMs ?? 0));
      const n = ++codeCount;
      const file = join(codeDir, `code-${n}.js`);
      const r = await bundleGame(entry, file, "web-code", false, { root: project });
      if (!r.ok) {
        errors.code = `bundle: ${r.reason}`;
        console.error(`${edits.join(", ")}: ${errors.code}`);
        tellError(edits);
        continue;
      }
      // The older bundles' files go (the page has imported them, or never will).
      for (const f of readdirSync(codeDir)) if (/^code-\d+\.js(\.map)?$/.test(f) && f !== `code-${n}.js` && f !== `code-${n}.js.map`) rmSync(join(codeDir, f), { force: true });
      const hadError = errors.code !== null;
      errors.code = null;
      if (hadError) tellError(edits);
      seq++;
      const hash = hashOf(new Uint8Array(readFileSync(file)));
      code = { seq, url: `_dev/code-${n}.js`, hash, uiOnly: edits.length > 0 && edits.every(p => /\.[jt]sx$/.test(p) && resolve(project, p) !== entry) };
      const steps = { saveToBundledMs: saved ? Math.max(0, Date.now() - saved) : null, bundleMs: round(r.ms), bytes: r.bytes, writtenAt: Date.now() };
      tell({ type: "code", ...code, edits, steps });
      console.log(`${edits.join(", ")}: bundled the game's code (${r.bytes} B) in ${steps.bundleMs} ms`);
    } while (again);
  } finally {
    bundling = false;
  }
}

watchDirs([project], () => {
  if (building || editing) return;
  const pm = projectInputs();
  if (changed(seenProject, pm).length || [...seenProject.keys()].some(k => !pm.has(k))) {
    seenProject = pm;
    console.log("project author inputs changed: a cold restart");
    void coldBuild();
    return;
  }
  const now = codeInputs();
  const edits = [...changed(seenSrc, now), ...[...seenSrc.keys()].filter((k) => !now.has(k))];
  if (!edits.length) return;
  seenSrc = now;
  if (!ready) { void coldBuild(); return; }
  const shown = edits;
  void bundleCode(shown);
  void check(shown);
}, { debounceMs: 30 });

// ── serving ─────────────────────────────────────────────────────────────────

const TYPES: Record<string, string> = { html: "text/html; charset=utf-8", js: "text/javascript", css: "text/css", wasm: "application/wasm", json: "application/json", png: "image/png", svg: "image/svg+xml", map: "application/json", webmanifest: "application/manifest+json" };
const NO_STORE = { "cache-control": "no-store" };
function isAllowedOrigin(req: Request): boolean {
  const origin = req.headers.get("origin");
  if (!origin) return true;
  if (hostOrigin && origin === hostOrigin) return true;
  try {
    return new URL(origin).host === req.headers.get("host");
  } catch {
    return false;
  }
}
function corsHeaders(req: Request): Record<string, string> {
  const origin = req.headers.get("origin");
  if (hostOrigin && origin === hostOrigin) {
    return {
      "access-control-allow-origin": hostOrigin,
      "access-control-allow-methods": "GET, OPTIONS",
      "vary": "Origin",
    };
  }
  return {};
}
function parseJsonOutput(text: string): unknown {
  const trimmed = text.trim();
  if (!trimmed) return null;
  try {
    return JSON.parse(trimmed);
  } catch {
    const start = trimmed.indexOf("{");
    const end = trimmed.lastIndexOf("}");
    if (start >= 0 && end > start) {
      try { return JSON.parse(trimmed.slice(start, end + 1)); } catch { return null; }
    }
    return null;
  }
}
function file(path: string): Response {
  const s = stat(path);
  if (!s?.isFile()) return new Response("not found", { status: 404, headers: NO_STORE });
  const ext = path.slice(path.lastIndexOf(".") + 1);
  return new Response(Bun.file(path), { headers: { "content-type": TYPES[ext] ?? "application/octet-stream", ...NO_STORE } });
}

/** A (re)connected page at `build` that applied changes up to `since`: what it missed, or a reload. */
function resync(ws: Socket, pageBuild: string, since: number): void {
  if (!ready) return;
  if (pageBuild !== build) return send(ws, { type: "reload", build });
  const files = [...fileSeq].filter(([, v]) => v.seq > since).map(([f, v]) => ({ path: `cooked/${f}`, hash: v.hash }));
  if (files.length) send(ws, { type: "files", seq, files, edits: [], steps: { resync: true } });
  if (code && code.seq > since) send(ws, { type: "code", ...code, edits: [], steps: { resync: true } });
  if (errorText()) send(ws, { type: "error", error: errorText(), edits: [] });
}

const server = Bun.serve({
  port,
  hostname: host,
  idleTimeout: 0,
  async fetch(req, srv) {
    const url = new URL(req.url);
    // Served under any prefix: the route is the path's tail after the last `_dev/` or `_server/` or the page's own files.
    const path = decodeURIComponent(url.pathname);
    if (workbench && /(?:^|\/)_dev\/ui-check$/.test(path) && req.method === "POST") {
      const origin = req.headers.get("origin");
      if (origin && new URL(origin).host !== req.headers.get("host")) return new Response("same-origin required", { status: 403 });
      try {
        const { frame, cell } = await req.json() as { frame: UiFrameSnapshot; cell: UiCell };
        return Response.json({ findings: checkFrame(frame, cell), measures: measureFrame(frame, cell) }, { headers: NO_STORE });
      } catch (error) { return Response.json({ error: String(error) }, { status: 400, headers: NO_STORE }); }
    }
    if (/(?:^|\/)probe$/.test(path)) {
      if (!isAllowedOrigin(req)) return new Response("same-origin probe required", { status: 403 });
      if (srv.upgrade(req, { data: { kind: "probe" } })) return undefined;
      return new Response("expected a WebSocket", { status: 426 });
    }
    const serverMatch = path.match(/(?:^|\/)_server(\/.*)?$/);
    if (serverMatch) {
      if (!serverUrl) {
        return new Response("game server is not running", { status: 503, headers: NO_STORE });
      }
      const tail = serverMatch[1] ?? "";
      if (tail === "/ws") {
        if (srv.upgrade(req, { data: { kind: "server", search: url.search, upstream: null, queue: [] } })) return undefined;
        return new Response("expected a WebSocket", { status: 426, headers: NO_STORE });
      }
      const target = `${serverUrl}/_server${tail}${url.search}`;
      const headers = new Headers(req.headers);
      headers.delete("host");
      const init: RequestInit = { method: req.method, headers };
      if (req.method !== "GET" && req.method !== "HEAD") {
        init.body = await req.arrayBuffer();
      }
      try {
        const upstream = await fetch(target, init);
        const resHeaders = new Headers(upstream.headers);
        resHeaders.set("cache-control", "no-store");
        return new Response(upstream.body, { status: upstream.status, headers: resHeaders });
      } catch (err) {
        return new Response(`game server proxy error: ${err instanceof Error ? err.message : String(err)}`, { status: 502, headers: NO_STORE });
      }
    }
    const dev = path.match(/(?:^|\/)_dev\/(status|socket|project)$/);
    if (dev && req.method === "OPTIONS") {
      if (!isAllowedOrigin(req)) return new Response("forbidden origin", { status: 403, headers: NO_STORE });
      return new Response(null, { status: 204, headers: { ...NO_STORE, ...corsHeaders(req) } });
    }
    if (dev?.[1] === "socket") {
      // A foreign website must not acquire the source-writing dev socket.
      if (!isAllowedOrigin(req)) return new Response("same-origin dev socket required", { status: 403 });
      if (srv.upgrade(req, { data: { kind: "dev", seq: 0 } })) return undefined;
      return new Response("expected a WebSocket", { status: 426, headers: NO_STORE });
    }
    if (dev?.[1] === "project") {
      if (!isAllowedOrigin(req)) return new Response("forbidden origin", { status: 403, headers: NO_STORE });
      const [projRes, assetsRes] = await Promise.all([
        runOg(["inspect", "project", "--json"]),
        runOg(["inspect", "assets", "--no-cook", "--json"]),
      ]);
      return Response.json(
        {
          ok: projRes.ok,
          project: projRes.ok ? parseJsonOutput(projRes.out) : null,
          assets: assetsRes.ok ? parseJsonOutput(assetsRes.out) : null,
          ready,
          build,
          error: errorText(),
        },
        { headers: { ...NO_STORE, ...corsHeaders(req) } },
      );
    }
    // A change's cooked files in one response (the relay carries a few requests at a time, so
    // a pack's dozens of files fetched one by one took several round trips): `?f=cooked/<path>`
    // repeated; each file as a u32 LE path length, the path (UTF-8), a u32 LE byte length and
    // the bytes. A missing file has the byte length 0xffffffff and no bytes.
    if (/(?:^|\/)_dev\/files$/.test(path)) {
      const enc = new TextEncoder();
      const parts: Uint8Array<ArrayBuffer>[] = [];
      for (const f of url.searchParams.getAll("f")) {
        if (!f.startsWith("cooked/") || f.split("/").includes("..")) return new Response("bad path", { status: 400, headers: NO_STORE });
        const name = enc.encode(f) as Uint8Array<ArrayBuffer>;
        const at = join(cookedDir, f.slice("cooked/".length));
        const bytes = stat(at)?.isFile() ? new Uint8Array(readFileSync(at)) as Uint8Array<ArrayBuffer> : null;
        const head = new DataView(new ArrayBuffer(4));
        head.setUint32(0, name.length, true);
        const len = new DataView(new ArrayBuffer(4));
        len.setUint32(0, bytes ? bytes.length : 0xffffffff, true);
        parts.push(new Uint8Array(head.buffer), name, new Uint8Array(len.buffer), ...(bytes ? [bytes] : []));
      }
      return new Response(new Blob(parts), { headers: { "content-type": "application/octet-stream", ...NO_STORE } });
    }
    if (dev?.[1] === "status") {
      if (!isAllowedOrigin(req)) return new Response("forbidden origin", { status: 403, headers: NO_STORE });
      return Response.json({ ready, build, error: errorText(), ...(last ? { last } : {}) }, { headers: { ...NO_STORE, ...corsHeaders(req) } });
    }
    if (!ready && !existsSync(join(out, "index.html"))) return new Response("og dev --web: building…", { status: 503, headers: { ...NO_STORE, "retry-after": "1" } });
    const rest = path.replace(/^\/+/, "");
    if (rest.split("/").includes("..")) return new Response("bad path", { status: 400, headers: NO_STORE });
    // The live cooked bundle: an edit's re-cook is what the page fetches.
    const cookedAt = rest.indexOf("cooked/");
    if (cookedAt >= 0 && (cookedAt === 0 || rest[cookedAt - 1] === "/")) return file(join(cookedDir, rest.slice(cookedAt + "cooked/".length)));
    // Any prefix (a proxy's ticket path) maps to the build's root: the longest tail that names a file.
    const parts = rest.split("/");
    for (let i = 0; i < parts.length; i++) {
      const tail = parts.slice(i).join("/");
      const at = join(out, tail || "index.html");
      if (stat(at)?.isFile()) return file(at);
    }
    if (rest === "" || rest.endsWith("/")) return file(join(out, "index.html"));
    return new Response("not found", { status: 404, headers: NO_STORE });
  },
  websocket: {
    open(ws) {
      if (ws.data.kind === "probe") return;
      if (ws.data.kind === "server") {
        if (!serverUrl) {
          ws.close(1011, "game server is not running");
          return;
        }
        const upstream = new WebSocket(`${serverUrl.replace(/^http/, "ws")}/_server/ws${ws.data.search}`);
        upstream.binaryType = "arraybuffer";
        ws.data.upstream = upstream;
        upstream.addEventListener("open", () => {
          if (ws.data.kind !== "server") return;
          for (const queued of ws.data.queue.splice(0)) {
            upstream.send(typeof queued === "string" ? queued : new Uint8Array(queued));
          }
        });
        upstream.addEventListener("message", (ev) => {
          try {
            if (typeof ev.data === "string") ws.send(ev.data);
            else if (ev.data instanceof ArrayBuffer) ws.send(new Uint8Array(ev.data));
          } catch {
            /* ignore closed client */
          }
        });
        upstream.addEventListener("close", (ev) => {
          try { ws.close(ev.code || 1000, ev.reason || ""); } catch { /* ignore */ }
        });
        upstream.addEventListener("error", () => {
          try { ws.close(1011, "upstream error"); } catch { /* ignore */ }
        });
        return;
      }
      sockets.add(ws);
      send(ws, { type: "hello", build, seq, ready, error: errorText() });
    },
    message(ws, text) {
      if (ws.data.kind === "probe") {
        let request: Record<string, unknown>;
        try { request = JSON.parse(String(text)); } catch { send(ws, { jsonrpc: "2.0", id: null, error: { code: -32700, message: "invalid JSON" } }); return; }
        if (!request || typeof request.method !== "string") { send(ws, { jsonrpc: "2.0", id: request?.id ?? null, error: { code: -32600, message: "invalid request" } }); return; }
        const page = [...sockets].at(-1);
        if (!page) { send(ws, { jsonrpc: "2.0", id: request.id ?? null, error: { code: -32000, message: "open the development page first" } }); return; }
        const id = ++probeSequence;
        const timeout = setTimeout(() => finishProbe(id, { error: { code: -32000, message: "development page did not answer" } }), 30_000);
        probeRequests.set(id, { client: ws, page, id: request.id ?? null, timeout });
        send(page, { type: "probe", id, method: request.method, params: request.params ?? {} });
        return;
      }
      if (ws.data.kind === "server") {
        const payload = typeof text === "string" ? text : new Uint8Array(text);
        if (ws.data.upstream && ws.data.upstream.readyState === WebSocket.OPEN) {
          ws.data.upstream.send(payload);
        } else {
          ws.data.queue.push(payload);
        }
        return;
      }
      let m: { type?: string; build?: string; seq?: number; kind?: "files" | "code"; ok?: boolean; ms?: number; steps?: unknown; error?: string };
      try {
        m = JSON.parse(String(text));
      } catch {
        return;
      }
      if (!m || typeof m !== "object" || Array.isArray(m)) return;
      if (m.type === "probeResult") {
        const result = m as Record<string, unknown>;
        const id = Number(result.id);
        if (probeRequests.get(id)?.page === ws) finishProbe(id, result.response as Record<string, unknown>);
        return;
      }
      if (m.type === "edit") sourceEdit(ws, m as Record<string, unknown>);
      if (m.type === "hello") resync(ws, String(m.build ?? ""), Number(m.seq ?? 0));
      if (m.type === "applied" && (m.kind === "files" || m.kind === "code")) {
        last = { kind: m.kind, ms: Number(m.ms ?? 0), at: Date.now(), steps: m.steps };
        console.log(`applied ${m.kind} #${m.seq}: ${m.ok ? "ok" : `refused (${m.error})`} in ${m.ms} ms save to frame ${JSON.stringify(m.steps)}`);
      }
    },
    close(ws) {
      for (const [id, pending] of probeRequests) {
        if (pending.client === ws) { clearTimeout(pending.timeout); probeRequests.delete(id); }
        else if (pending.page === ws) finishProbe(id, { error: { code: -32000, message: "development page disconnected" } });
      }
      if (ws.data.kind === "probe") return;
      if (ws.data.kind === "server") {
        try { ws.data.upstream?.close(); } catch { /* ignore */ }
        ws.data.upstream = null;
        return;
      }
      sockets.delete(ws);
    },
  },
});

for (const sig of ["SIGINT", "SIGTERM"] as const) {
  process.on(sig, () => {
    stopCooker();
    stopDevServer();
    process.exit(0);
  });
}

await coldBuild();
// One JSON line when ready (a supervisor may wait for it instead of polling _dev/status).
process.stdout.write(JSON.stringify({ event: "ready", url: `http://${host === "0.0.0.0" ? "127.0.0.1" : host}:${server.port}/`, build, ...(serverUrl ? { serverUrl } : {}), error: errorText() }) + "\n");
