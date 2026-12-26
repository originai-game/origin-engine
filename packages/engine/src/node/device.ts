// `og run --device`: the publish build played in a real browser, timed.
//
//   bun src/node/device.ts --dist <publish build> --project <root> --device <target> --out <dir>
//       [--seconds N (default 5)] [--inputs path] [--port P] [--headed] [--chrome <path>]
//       [--cert <pem> --key <pem>] [--host <ip>] [--size WxH] [--json]
//   bun src/node/device.ts --preflight --device <target> [options]   (og runs it before the build:
//       the options and the target's tools only)
//
// The build (og build --publish, which og made) is served with its `_headers`
// and COOP/COEP/CORP on 127.0.0.1, or on 0.0.0.0 for the iPhone, the one
// target that reaches it over the network; the URLs are printed. `<target>`:
//
//   chrome            this machine's Chrome (--chrome, $CHROME, $CHROME_PATH, the
//                     agent-browser install, /Applications, PATH), headless unless
//                     --headed, over the DevTools protocol at http://127.0.0.1:<port>/
//   safari            this Mac's Safari over WebDriver (safaridriver), in a window
//                     at http://127.0.0.1:<port>/
//   android[:serial]  Chrome on a phone over adb: `adb reverse` serves the page at the
//                     phone's own localhost (a secure context, so isolation holds) and
//                     `adb forward ... localabstract:chrome_devtools_remote` reaches
//                     its DevTools; the same driver, with touch
//   iphone[:udid]     Safari on an iPhone over WebDriver (safaridriver, macOS), at the
//   ios[:udid]        LAN URL (a private address on en*/eth*/wlan* first; --host <ip>
//                     names another); isolation and WebGPU need a secure context
//                     there, so pass --cert/--key (mkcert) to serve HTTPS
//
// chrome, safari and android open the page at localhost, already a secure
// context, so --cert/--key (and --host) are the iPhone's only.
//
// The page is opened cold (no-store, no sw.js served, and on a DevTools target
// the origin's storage cleared first), the play gate passed with a real tap or click,
// and the engine's own telemetry read: `og:first-frame` (ms from navigation
// to the first frame drawn behind the gate), `__runtime_probe__.hello()`
// (the tier), and after a second of warm-up the engine's performance record
// (`__runtime_probe__.perf`: its `frame interval` and `frame work` lines)
// over --seconds. Writes
// <out>/device.json and <out>/report.md (findings
// with a fix each, then the measures; no score) and prints one line (or one
// JSON line with --json). A missing prerequisite exits 1 with one line
// naming the fix; a page that fails (error card, no first frame, the gate
// not passing) exits 1 with what it saw. SIGINT, SIGTERM and SIGHUP undo what the
// run set up (adb reverse/forward, the Chrome profile, the WebDriver
// session, the server) and exit 130, 143 or 129.

import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { networkInterfaces, tmpdir } from "node:os";
import type { BootPhases } from "../web/worker/state.ts";
import type { WebPipelineCompile } from "../../types/internal.d.ts";

declare module "node:fs" {
  export function mkdtempSync(prefix: string): string;
  export function readdirSync(path: string): string[];
}
declare module "node:path" {
  export const posix: { normalize(path: string): string };
}
import { posix } from "node:path";

interface Proc {
  kill(): void;
  readonly exited: Promise<number>;
}
declare const Bun: {
  serve(o: {
    port: number;
    hostname: string;
    development?: boolean;
    tls?: { cert: string; key: string };
    fetch(req: Request): Response | Promise<Response>;
  }): { port: number; stop(force?: boolean): void };
  file(path: string): Blob & { exists(): Promise<boolean> };
  spawn(cmd: string[], o?: { stdout?: string; stderr?: string }): Proc;
  spawnSync(cmd: string[], o?: { stdout?: string; stderr?: string }): { exitCode: number; stdout: Uint8Array; stderr: Uint8Array };
  which(cmd: string): string | null;
};

const argv = process.argv.slice(2);
/** The last occurrence wins, so a caller can override a forwarded option. */
const opt = (name: string) => {
  const i = argv.lastIndexOf(name);
  return i >= 0 ? argv[i + 1] : undefined;
};
const flag = (name: string) => argv.includes(name);

/** A missing prerequisite or a failed page: one line, exit 1. */
class Refusal extends Error {}
const refuse = (line: string): never => {
  throw new Refusal(line);
};

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
const decode = (b: Uint8Array) => new TextDecoder().decode(b);

/** How long one call to a browser (a DevTools command, a WebDriver request) may take unless it says otherwise. */
const CALL_MS = 30_000;

/** What the run set up, newest last: undone newest first by cleanUp (main's end, SIGINT, SIGTERM, SIGHUP). */
const undo: Array<() => Promise<void>> = [];
let cleaning: Promise<void> | null = null;

/** Register `f` to run once on the way out; the returned function runs it now (still once). */
function onExit(f: () => unknown): () => Promise<void> {
  let done: Promise<void> | null = null;
  const once = () =>
    (done ??= Promise.resolve()
      .then(f)
      .then(
        () => {},
        () => {},
      ));
  undo.push(once);
  return once;
}

const cleanUp = () =>
  (cleaning ??= (async () => {
    while (undo.length) await undo.pop()!();
  })());

// ── serving ───────────────────────────────────────────────────────────

const TYPES: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".css": "text/css; charset=utf-8",
  ".wasm": "application/wasm",
  ".json": "application/json",
  ".webmanifest": "application/manifest+json",
  ".png": "image/png",
  ".ogb": "application/octet-stream",
};

const ISOLATION: Record<string, string> = {
  "cross-origin-opener-policy": "same-origin",
  "cross-origin-embedder-policy": "require-corp",
  "cross-origin-resource-policy": "cross-origin",
};

/** The build's `_headers` (Netlify/Cloudflare Pages format) as pattern → headers. */
function readHeaders(dist: string): Array<{ pattern: string; headers: Record<string, string> }> {
  const file = join(dist, "_headers");
  if (!existsSync(file)) return [];
  const rules: Array<{ pattern: string; headers: Record<string, string> }> = [];
  for (const line of readFileSync(file, "utf8").split("\n")) {
    if (!line.trim()) continue;
    if (!/^\s/.test(line)) rules.push({ pattern: line.trim(), headers: {} });
    else if (rules.length) {
      const [k, ...v] = line.trim().split(":");
      rules[rules.length - 1]!.headers[k!.trim().toLowerCase()] = v.join(":").trim();
    }
  }
  return rules;
}

const matches = (pattern: string, path: string) =>
  pattern === path || (pattern.endsWith("*") && path.startsWith(pattern.slice(0, -1))) || (pattern.startsWith("/*.") && path.endsWith(pattern.slice(2)));

interface Served {
  readonly port: number;
  readonly scheme: "http" | "https";
  /** The headers sent for the page and the wasm, as the device received them. */
  readonly sent: Record<string, Record<string, string>>;
  /** Paths answered, in order (the first load's). */
  readonly paths: string[];
  stop(): void;
}

function serveBuild(dist: string, port: number, tls: { cert: string; key: string } | null, hostname: string): Served {
  const rules = readHeaders(dist);
  const sent: Record<string, Record<string, string>> = {};
  const paths: string[] = [];
  const answer = (status: number, body: string) => new Response(body, { status, headers: { "cache-control": "no-store", ...ISOLATION } });
  const server = Bun.serve({
    port,
    hostname,
    // A bad request never shows Bun's development error page (with this machine's paths).
    development: false,
    ...(tls ? { tls } : {}),
    async fetch(req) {
      const url = new URL(req.url);
      let rel: string;
      try {
        rel = posix.normalize(decodeURIComponent(url.pathname));
      } catch {
        return answer(400, "bad request");
      }
      if (rel.endsWith("/")) rel += "index.html";
      const path = join(dist, rel);
      if (paths.length < 400) paths.push(url.pathname);
      // No service worker: on a secure context (Android's localhost, the iPhone
      // over HTTPS) the shell registers sw.js, which answers game.js, the wasm
      // and the packs from its cache, so a later run on the same --port would
      // be timed warm and could pair a new index.html with an old build's
      // files. Its registration fails on the 404 and the page plays on.
      if (rel === "/sw.js" || !path.startsWith(dist) || !(await Bun.file(path).exists())) return answer(404, "not found");
      const headers: Record<string, string> = {};
      for (const r of rules) if (matches(r.pattern, rel)) Object.assign(headers, r.headers);
      Object.assign(headers, ISOLATION);
      // The device's HTTP cache never answers (and with no sw.js, no service worker does).
      headers["cache-control"] = "no-store";
      headers["content-type"] = TYPES[rel.slice(rel.lastIndexOf("."))] ?? "application/octet-stream";
      if (rel === "/index.html" || rel.endsWith(".wasm")) sent[rel === "/index.html" ? "/" : rel] = { ...headers };
      return new Response(Bun.file(path), { headers });
    },
  });
  return { port: server.port, scheme: tls ? "https" : "http", sent, paths, stop: () => server.stop(true) };
}

/** Interfaces a phone's Wi-Fi is not on: VPN tunnels, bridges, VMs, containers. */
const VIRTUAL = /^(utun|tun|tap|ppp|ipsec|gif|stf|bridge|br-|virbr|vmnet|vboxnet|docker|veth|awdl|llw|anpi|zt|tailscale|wg)/;
/** Ethernet and Wi-Fi interface names (macOS en*, Linux eth*, en*, wlan*, wl*). */
const PHYSICAL = /^(en|eth|wlan|wl)/;
/** 10/8, 172.16/12, 192.168/16. */
const isPrivate = (address: string) => {
  const [a, b] = address.split(".").map(Number);
  return a === 10 || (a === 172 && b! >= 16 && b! <= 31) || (a === 192 && b === 168);
};

/**
 * This machine's LAN IPv4 addresses, the likeliest for a phone on the same
 * Wi-Fi first: link-local 169.254/16 dropped, tunnels, bridges and VM or
 * container interfaces last, private (RFC 1918) addresses before public
 * ones, and Ethernet or Wi-Fi interface names before others.
 */
function lanAddresses(): Array<{ address: string; iface: string }> {
  const out: Array<{ address: string; iface: string }> = [];
  for (const [iface, list] of Object.entries(networkInterfaces()))
    for (const a of list ?? []) if (!a.internal && (a.family === "IPv4" || a.family === 4) && !a.address.startsWith("169.254.")) out.push({ address: a.address, iface });
  const rank = (x: { address: string; iface: string }) => (VIRTUAL.test(x.iface) ? 4 : 0) + (isPrivate(x.address) ? 0 : 2) + (PHYSICAL.test(x.iface) ? 0 : 1);
  return out.sort((x, y) => rank(x) - rank(y));
}

// ── drivers ───────────────────────────────────────────────────────────

/** What the measurement needs of a browser: open a page, evaluate, tap at a point or an element, close. */
interface Driver {
  readonly name: string;
  open(url: string): Promise<void>;
  /** An expression's value (Promises awaited), by value; rejected after `ms` (default CALL_MS). */
  eval<T>(expression: string, ms?: number): Promise<T>;
  /** A real tap (or click) on the element `selector` matches. */
  tap(selector: string): Promise<void>;
  /** Console errors and uncaught exceptions seen so far (CDP only). */
  errors(): string[];
  close(): Promise<void>;
}

/** A DevTools protocol client on a browser endpoint, with one page attached (flattened sessions). */
class Cdp implements Driver {
  readonly name: string;
  readonly #ws: WebSocket;
  readonly #pending = new Map<number, { method: string; timer: ReturnType<typeof setTimeout>; resolve(v: unknown): void; reject(e: Error): void }>();
  /** Why the connection is gone (every later call is refused with it), or null while it is open. */
  #lost: string | null = null;
  readonly #errors: string[] = [];
  readonly #touch: boolean;
  viewport?: { width: number; height: number };
  readonly #onClose: () => Promise<void>;
  #next = 1;
  #session: string | null = null;
  #target: string | null = null;

  private constructor(name: string, ws: WebSocket, touch: boolean, onClose: () => Promise<void>) {
    this.name = name;
    this.#ws = ws;
    this.#touch = touch;
    this.#onClose = onClose;
    // A closed or failed connection answers every call still waiting, and every later one.
    const lose = (how: string) => {
      if (this.#lost) return;
      this.#lost = `the DevTools connection to ${name} ${how}`;
      for (const p of this.#pending.values()) {
        clearTimeout(p.timer);
        p.reject(new Error(`${p.method}: ${this.#lost}`));
      }
      this.#pending.clear();
    };
    ws.addEventListener("close", () => lose("closed"));
    ws.addEventListener("error", () => lose("failed"));
    ws.addEventListener("message", (e) => {
      const m = JSON.parse(String((e as MessageEvent).data)) as { id?: number; result?: unknown; error?: { message: string }; method?: string; params?: Record<string, unknown>; sessionId?: string };
      if (m.id !== undefined) {
        const p = this.#pending.get(m.id);
        this.#pending.delete(m.id);
        if (p) clearTimeout(p.timer);
        if (m.error) p?.reject(new Error(m.error.message));
        else p?.resolve(m.result);
        return;
      }
      if (m.sessionId !== this.#session) return;
      if (m.method === "Runtime.consoleAPICalled" && m.params?.["type"] === "error") {
        const args = (m.params["args"] as Array<{ value?: unknown; description?: string }>) ?? [];
        this.#errors.push(args.map((a) => (a.value !== undefined ? String(a.value) : (a.description ?? ""))).join(" ").slice(0, 400));
      } else if (m.method === "Runtime.exceptionThrown") {
        const d = m.params?.["exceptionDetails"] as { text?: string; exception?: { description?: string } } | undefined;
        this.#errors.push((d?.exception?.description ?? d?.text ?? "exception").split("\n")[0]!.slice(0, 400));
      }
    });
  }

  static async connect(name: string, url: string, touch: boolean, onClose: () => Promise<void>): Promise<Cdp> {
    const ws = new WebSocket(url);
    await new Promise<void>((ok, fail) => {
      const timer = setTimeout(() => {
        fail(new Error(`DevTools at ${url} did not answer in 15 s`));
        ws.close();
      }, 15_000);
      ws.addEventListener("open", () => {
        clearTimeout(timer);
        ok();
      });
      ws.addEventListener("error", () => {
        clearTimeout(timer);
        fail(new Error(`could not connect to DevTools at ${url}`));
      });
    });
    return new Cdp(name, ws, touch, onClose);
  }

  /** One command; rejected when no answer comes in `ms` or the connection goes. */
  send<T = unknown>(method: string, params: Record<string, unknown> = {}, session: string | null = this.#session, ms = CALL_MS): Promise<T> {
    if (this.#lost) return Promise.reject(new Error(`${method}: ${this.#lost}`));
    const id = this.#next++;
    return new Promise<T>((resolve, reject) => {
      const timer = setTimeout(() => {
        this.#pending.delete(id);
        reject(new Error(`${method}: ${this.name} did not answer in ${ms / 1000} s`));
      }, ms);
      this.#pending.set(id, { method, timer, resolve: resolve as (v: unknown) => void, reject });
      try {
        this.#ws.send(JSON.stringify({ id, method, params, ...(session ? { sessionId: session } : {}) }));
      } catch (e) {
        clearTimeout(timer);
        this.#pending.delete(id);
        reject(e instanceof Error ? e : new Error(String(e)));
      }
    });
  }

  async open(url: string): Promise<void> {
    const { targetId } = await this.send<{ targetId: string }>("Target.createTarget", { url: "about:blank" }, null);
    this.#target = targetId;
    const { sessionId } = await this.send<{ sessionId: string }>("Target.attachToTarget", { targetId, flatten: true }, null);
    this.#session = sessionId;
    await this.send("Page.enable");
    await this.send("Runtime.enable");
    if (this.viewport) await this.send("Emulation.setDeviceMetricsOverride", { ...this.viewport, deviceScaleFactor: 1, mobile: false });
    await this.send("Page.bringToFront");
    // Cold means cold on a browser that has seen this origin before (a phone's
    // Chrome, an earlier run on the same --port): its service worker, caches
    // and storage go first.
    const origin = new URL(url).origin;
    try {
      await this.send("Storage.clearDataForOrigin", { origin, storageTypes: "all" });
    } catch (e) {
      refuse(`could not clear ${origin}'s storage before the cold load (${(e as Error).message})`);
    }
    await this.send("Page.navigate", { url });
  }

  async eval<T>(expression: string, ms = CALL_MS): Promise<T> {
    const r = await this.send<{ result: { value?: T }; exceptionDetails?: { text: string; exception?: { description?: string } } }>(
      "Runtime.evaluate",
      {
        expression,
        awaitPromise: true,
        returnByValue: true,
        userGesture: false,
      },
      this.#session,
      ms,
    );
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
    return r.result.value as T;
  }

  async tap(selector: string): Promise<void> {
    const at = await this.eval<{ x: number; y: number } | null>(
      `(() => { const e = document.querySelector(${JSON.stringify(selector)}); if (!e) return null; const r = e.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()`,
    );
    if (!at) refuse(`the page has no ${selector} to tap`);
    const { x, y } = at!;
    if (this.#touch) {
      await this.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] });
      await sleep(60);
      await this.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
    } else {
      await this.send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
      await this.send("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button: "left", buttons: 1, clickCount: 1 });
      await sleep(40);
      await this.send("Input.dispatchMouseEvent", { type: "mouseReleased", x, y, button: "left", buttons: 0, clickCount: 1 });
    }
  }

  errors(): string[] {
    return [...this.#errors];
  }

  async close(): Promise<void> {
    if (this.#target) await this.send("Target.closeTarget", { targetId: this.#target }, null, 5_000).catch(() => {});
    this.#ws.close();
    await this.#onClose();
  }
}

/** The local Chrome: --chrome, $CHROME, $CHROME_PATH, the agent-browser install, /Applications, PATH. */
function findChrome(): string {
  const given = opt("--chrome") ?? process.env.CHROME ?? process.env.CHROME_PATH;
  if (given) {
    if (!existsSync(given)) refuse(`no Chrome at ${given}: point --chrome (or CHROME) at the browser's executable`);
    return given;
  }
  const home = process.env.HOME ?? "";
  const candidates: string[] = [];
  const installs = join(home, ".agent-browser", "browsers");
  if (existsSync(installs))
    for (const d of readdirSync(installs).filter((n) => n.startsWith("chrome-")).sort().reverse())
      candidates.push(
        process.platform === "darwin"
          ? join(installs, d, "Google Chrome for Testing.app", "Contents", "MacOS", "Google Chrome for Testing")
          : join(installs, d, "chrome"),
      );
  if (process.platform === "darwin")
    candidates.push(
      "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
      "/Applications/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing",
      "/Applications/Chromium.app/Contents/MacOS/Chromium",
    );
  for (const c of candidates) if (existsSync(c)) return c;
  for (const name of ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser"]) {
    const p = Bun.which(name);
    if (p) return p;
  }
  return refuse("no Chrome found: install Google Chrome, or pass --chrome <path> (or set CHROME)");
}

/**
 * The switches that turn WebGPU on in a launched Chrome (this run's, and the
 * engine's web test harness, tests/web/cdp.ts). Headless Chrome on Linux, with
 * or without a GPU, and headed Chrome on a Linux host without one (no
 * /dev/dri, no /dev/nvidia0) run WebGPU on SwiftShader's Vulkan while the
 * compositor runs on ANGLE over GL or in software, and no shared image serves
 * both for a WebGPU canvas: the first present fails in the GPU process
 * ("Could not find SharedImageBackingFactory ... WebgpuSwapChainTexture"),
 * Chrome destroys the device and drops the page's WebGPU instance, so the
 * next device is lost at once ("A valid external Instance reference no
 * longer exists") and requestAdapter answers null. On an NVIDIA L4 (driver
 * 580, Chrome 157) `--enable-features=WebGPU` alone gave only SwiftShader
 * adapters and lost the device that way; the sets that reach the NVIDIA
 * adapter (ANGLE on native Vulkan with --disable-vulkan-surface) leave the
 * compositor in software, which never shows the canvas (the page stays its
 * background while a readback of the frame is whole). There ANGLE and the
 * compositor run on SwiftShader's Vulkan too, sharing its images with WebGPU
 * (the system Vulkan driver, such as lavapipe or NVIDIA's, would be another
 * device). Chrome reads one --enable-features, so the features are joined.
 */
export function webGpuSwitches(
  headless: boolean,
  platform = process.platform,
  gpu = existsSync("/dev/dri") || existsSync("/dev/nvidia0"),
): string[] {
  // On GPU hosts use page readback, not the headless compositor's canvas.
  if (platform === "linux" && headless && process.env.OG_WEB_GPU === "nvidia") {
    return ["--use-angle=vulkan", "--enable-features=WebGPU,Vulkan", "--disable-vulkan-surface"];
  }
  if (platform === "linux" && (headless || !gpu)) return ["--use-angle=vulkan", "--use-vulkan=swiftshader", "--enable-features=WebGPU,Vulkan"];
  return ["--enable-features=WebGPU"];
}

async function launchChrome(width: number, height: number): Promise<Driver> {
  const chrome = findChrome();
  const profile = mkdtempSync(join(tmpdir(), "og-device-"));
  let proc: Proc | null = null;
  const quit = onExit(async () => {
    if (proc) {
      proc.kill();
      await proc.exited;
    }
    rmSync(profile, { recursive: true, force: true });
  });
  proc = Bun.spawn(
    [
      chrome,
      ...(flag("--headed") ? [] : ["--headless=new"]),
      "--no-first-run",
      "--no-default-browser-check",
      "--disable-features=MacAppCodeSignClone",
      `--user-data-dir=${profile}`,
      `--window-size=${width},${height}`,
      "--hide-scrollbars",
      ...(process.platform === "darwin" ? ["--use-angle=metal"] : []),
      "--enable-unsafe-webgpu",
      ...webGpuSwitches(!flag("--headed")),
      // Chrome refuses to start as root (a container, a rented GPU host) without it.
      ...(process.getuid?.() === 0 ? ["--no-sandbox"] : []),
      "--ignore-gpu-blocklist",
      "--enable-unsafe-swiftshader",
      "--autoplay-policy=user-gesture-required",
      "--remote-debugging-port=0",
      "about:blank",
    ],
    { stdout: "ignore", stderr: "ignore" },
  );
  const portFile = join(profile, "DevToolsActivePort");
  const t0 = performance.now();
  while (!existsSync(portFile) || readFileSync(portFile, "utf8").split("\n").length < 2) {
    if (performance.now() - t0 > 20_000) refuse(`${chrome} did not open its DevTools port in 20 s: is it a Chrome (or Chromium) executable?`);
    await sleep(50);
  }
  const [port, path] = readFileSync(portFile, "utf8").trim().split("\n");
  const driver = await Cdp.connect(`chrome (${basename(chrome)}${flag("--headed") ? ", headed" : ", headless"})`, `ws://127.0.0.1:${port}${path}`, false, quit);
  // DevTools may be ready before Linux Chrome finishes initializing its GPU.
  // Collect GPU info before the game requests its WebGPU adapter.
  if (process.platform === "linux") await driver.send("SystemInfo.getInfo");
  // --window-size includes browser chrome. Only desktop runs own the viewport.
  driver.viewport = { width, height };
  return driver;
}

const NO_ADB = "no adb on PATH: install Android platform-tools (`brew install android-platform-tools`, or the SDK's platform-tools)";
const NO_SAFARIDRIVER = "og run --device safari and iphone need macOS with safaridriver (it ships with Safari; run `safaridriver --enable` once)";

function adb(serial: string | null, ...args: string[]): string {
  const r = Bun.spawnSync(["adb", ...(serial ? ["-s", serial] : []), ...args], { stdout: "pipe", stderr: "pipe" });
  if (r.exitCode !== 0) refuse(`adb ${args.join(" ")} failed: ${decode(r.stderr).trim().split("\n")[0]} (is the phone unlocked and USB debugging allowed?)`);
  return decode(r.stdout).trim();
}

/** Chrome on an Android phone: the page at its own localhost (adb reverse), DevTools forwarded to this machine. */
async function connectAndroid(wanted: string | null, port: number, scheme: string): Promise<{ driver: Driver; url: string }> {
  if (!Bun.which("adb")) refuse(NO_ADB);
  const devices = adb(null, "devices")
    .split("\n")
    .slice(1)
    .map((l) => l.trim().split(/\s+/))
    .filter((p) => p[1] === "device")
    .map((p) => p[0]!);
  if (devices.length === 0) refuse("no Android device: connect one with USB debugging on (Settings > Developer options) and accept the prompt; `adb devices` lists it");
  if (wanted && !devices.includes(wanted)) refuse(`no Android device ${wanted}: adb lists ${devices.join(", ")}`);
  if (!wanted && devices.length > 1) refuse(`several Android devices (${devices.join(", ")}): pass --device android:<serial>`);
  const serial = wanted ?? devices[0]!;
  let forwarded = 0;
  const cleanup = onExit(() => {
    if (forwarded) Bun.spawnSync(["adb", "-s", serial, "forward", "--remove", `tcp:${forwarded}`], { stdout: "ignore", stderr: "ignore" });
    Bun.spawnSync(["adb", "-s", serial, "reverse", "--remove", `tcp:${port}`], { stdout: "ignore", stderr: "ignore" });
  });
  adb(serial, "reverse", `tcp:${port}`, `tcp:${port}`);
  adb(serial, "shell", "am", "start", "-n", "com.android.chrome/com.google.android.apps.chrome.Main", "-d", "about:blank");
  forwarded = Number(adb(serial, "forward", "tcp:0", "localabstract:chrome_devtools_remote"));
  let ws: string | null = null;
  for (let i = 0; i < 50 && !ws; i++) {
    try {
      ws = ((await (await fetch(`http://127.0.0.1:${forwarded}/json/version`, { signal: AbortSignal.timeout(2000) })).json()) as { webSocketDebuggerUrl?: string }).webSocketDebuggerUrl ?? null;
    } catch {
      await sleep(200);
    }
  }
  if (!ws) refuse(`Chrome on ${serial} does not answer DevTools: open Chrome on the phone once, and allow USB debugging`);
  const model = adb(serial, "shell", "getprop", "ro.product.model");
  const driver = await Cdp.connect(`android ${model} (${serial})`, ws!.replace(/^ws:\/\/[^/]+/, `ws://127.0.0.1:${forwarded}`), true, cleanup);
  return { driver, url: `${scheme}://localhost:${port}/` };
}

const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
const IPHONE_FIX =
  "on the iPhone turn on Settings > Apps > Safari > Advanced > Web Inspector and Remote Automation; on the Mac turn on Safari > Develop > Allow Remote Automation, run `safaridriver --enable` once and pair the phone in Xcode (Window > Devices and Simulators)";
const SAFARI_FIX =
  "quit a Safari that is already open (one not launched by safaridriver rejects every session, and the request times out), run `sudo safaridriver --enable` once (or Safari > Develop > Allow Remote Automation), and close any other WebDriver session: Safari admits one at a time";

/**
 * Safari over WebDriver (safaridriver): on an iPhone (`udid` names one), or
 * this Mac's own (`mac`), in a window whose viewport is `size`.
 */
async function connectSafari(target: { mac: true; size: [number, number] } | { mac: false; udid: string | null }): Promise<Driver> {
  const fix = target.mac ? SAFARI_FIX : IPHONE_FIX;
  const where = target.mac ? "this Mac" : "the iPhone";
  if (process.platform !== "darwin" || !Bun.which("safaridriver")) refuse(NO_SAFARIDRIVER);
  const probe = Bun.serve({ port: 0, hostname: "127.0.0.1", fetch: () => new Response("") });
  const port = probe.port;
  probe.stop(true);
  const base = `http://127.0.0.1:${port}`;
  /** One WebDriver request; rejected when safaridriver does not answer in `ms`. */
  const call = async <T>(method: string, path: string, body?: unknown, ms = CALL_MS): Promise<T> => {
    let r: Response;
    try {
      r = await fetch(`${base}${path}`, {
        method,
        headers: { "content-type": "application/json" },
        signal: AbortSignal.timeout(ms),
        ...(body === undefined ? {} : { body: JSON.stringify(body) }),
      });
    } catch (e) {
      throw new Error((e as Error).name === "TimeoutError" ? `${method} ${path}: safaridriver did not answer in ${ms / 1000} s` : `${method} ${path}: ${(e as Error).message}`);
    }
    const j = (await r.json()) as { value: T & { error?: string; message?: string } };
    if (!r.ok) throw new Error(`${j.value.error ?? r.status}: ${j.value.message ?? ""}`);
    return j.value;
  };
  let session: string | null = null;
  let proc: Proc | null = null;
  const quit = onExit(async () => {
    if (session) await call("DELETE", `/session/${session}`, undefined, 10_000).catch(() => {});
    if (proc) {
      proc.kill();
      await proc.exited;
    }
  });
  proc = Bun.spawn(["safaridriver", "-p", String(port)], { stdout: "ignore", stderr: "ignore" });
  let up = false;
  for (let i = 0; i < 50 && !up; i++) {
    try {
      up = (await fetch(`${base}/status`)).ok;
    } catch {
      await sleep(100);
    }
  }
  if (!up) refuse(`safaridriver did not start: ${fix}`);
  try {
    const s = await call<{ sessionId: string }>(
      "POST",
      "/session",
      { capabilities: { alwaysMatch: target.mac ? { browserName: "safari", platformName: "mac" } : { browserName: "safari", platformName: "iOS", ...(target.udid ? { "safari:deviceUDID": target.udid } : {}) } } },
      120_000,
    );
    session = s.sessionId;
  } catch (e) {
    // The whole answer: safaridriver names the device it found and why it
    // could not use it on the lines after the first.
    const why = (e as Error).message.split("\n").map((l) => l.trim()).filter(Boolean).join("; ");
    return refuse(`safaridriver could not open Safari on ${where} (${why}): ${fix}`);
  }
  await call("POST", `/session/${session}/timeouts`, { script: 120_000, pageLoad: 120_000 });
  const evalIn = async <T>(expression: string, ms = CALL_MS) => {
    const r = await call<{ ok?: T; err?: string }>(
      "POST",
      `/session/${session}/execute/async`,
      {
        script: `const done = arguments[arguments.length - 1]; Promise.resolve().then(() => (${expression})).then((v) => done({ ok: v }), (e) => done({ err: String(e && e.stack || e) }));`,
        args: [],
      },
      ms,
    );
    if (r.err !== undefined) throw new Error(r.err);
    return r.ok as T;
  };
  let version = "";
  if (target.mac) {
    // The window's outer size, then the viewport measured and the chrome around it added.
    const [w, h] = target.size;
    await call("POST", `/session/${session}/window/rect`, { x: 0, y: 0, width: w, height: h + 100 });
    for (let i = 0; i < 3; i++) {
      const inner = await evalIn<{ w: number; h: number; ua: string }>("({ w: innerWidth, h: innerHeight, ua: navigator.userAgent })");
      version = /Version\/([\d.]+)/.exec(inner.ua)?.[1] ?? "";
      if (inner.w === w && inner.h === h) break;
      const rect = await call<{ width: number; height: number }>("GET", `/session/${session}/window/rect`);
      await call("POST", `/session/${session}/window/rect`, { width: rect.width + w - inner.w, height: rect.height + h - inner.h });
    }
  }
  return {
    name: target.mac ? `safari (Safari ${version}, macOS)` : `iphone${target.udid ? ` (${target.udid})` : ""}`,
    open: async (url) => void (await call("POST", `/session/${session}/url`, { url }, 130_000)),
    eval: evalIn,
    tap: async (selector) => {
      const el = await call<Record<string, string>>("POST", `/session/${session}/element`, { using: "css selector", value: selector });
      await call("POST", `/session/${session}/element/${el[ELEMENT]}/click`, {});
    },
    errors: () => [],
    close: quit,
  };
}

// ── measuring ─────────────────────────────────────────────────────────

interface Stats {
  count: number;
  mean: number;
  p50: number;
  p95: number;
  p99: number;
  max: number;
}

interface DeviceInfo {
  userAgent: string;
  platform: string;
  mobile: boolean;
  dpr: number;
  viewport: { width: number; height: number };
  screen: { width: number; height: number };
  canvas: { width: number; height: number } | null;
  hardwareConcurrency: number | null;
  deviceMemory: number | null;
  crossOriginIsolated: boolean;
  isSecureContext: boolean;
}

const DEVICE_INFO = `(async () => {
  const nav = navigator;
  const c = document.querySelector("canvas");
  const ua = nav.userAgentData;
  return {
    userAgent: nav.userAgent,
    platform: (ua && ua.platform) || nav.platform || "",
    mobile: ua ? !!ua.mobile : /Mobi|iPhone|Android/.test(nav.userAgent),
    dpr: devicePixelRatio,
    viewport: { width: innerWidth, height: innerHeight },
    screen: { width: screen.width, height: screen.height },
    canvas: c ? { width: Math.round(c.clientWidth * devicePixelRatio), height: Math.round(c.clientHeight * devicePixelRatio) } : null,
    hardwareConcurrency: nav.hardwareConcurrency || null,
    deviceMemory: nav.deviceMemory || null,
    crossOriginIsolated: !!globalThis.crossOriginIsolated,
    isSecureContext: !!globalThis.isSecureContext,
  };
})()`;

/** Poll `expression` until it is truthy (its value) or `ms` pass (null); a stuck evaluation counts against `ms`. */
async function until<T>(d: Driver, expression: string, ms: number): Promise<T | null> {
  const t0 = performance.now();
  for (;;) {
    let v: T | null = null;
    try {
      v = await d.eval<T>(expression, Math.max(1000, Math.min(CALL_MS, ms - (performance.now() - t0))));
    } catch {
      // The page is navigating (or did not answer in time); ask again.
    }
    if (v) return v;
    if (performance.now() - t0 > ms) return null;
    await sleep(100);
  }
}

const mark = (name: string) => `(performance.getEntriesByName(${JSON.stringify(name)})[0] || {}).startTime || 0`;
const FAILED = `(() => { const c = document.getElementById("og-error"); return c && !c.hidden ? (c.textContent || "").trim().replace(/\\s+/g, " ").slice(0, 1500) : ""; })()`;

/** What the page shows of its loading: how far the bar is and the step's caption ("65 %, Preparing graphics 41/96"). */
const LOADING = `(() => { const at = (id) => document.getElementById(id); return ((at("og-boot") && at("og-boot").getAttribute("aria-valuenow")) || 0) + " %, " + ((at("og-boot-label") && at("og-boot-label").textContent) || "no caption"); })()`;
/** How long the loading may show no change before the run gives up: longer than the page itself waits for a silent Worker (120 s), whose card says more. */
const LOADING_STALL_MS = 130_000;

/** A line of the performance record's report (`__runtime_probe__.perf("report")`, author/perf.rs). */
interface PerfLine {
  line: string;
  frames: number;
  mean: number;
  median: number;
  p95: number;
  p99: number;
  max: number;
}

/** The record's line `name` as the report's Stats; nothing recorded is all zeros. */
function lineStats(lines: readonly PerfLine[], name: string): Stats {
  const l = lines.find((x) => x.line === name);
  return l ? { count: l.frames, mean: l.mean, p50: l.median, p95: l.p95, p99: l.p99, max: l.max } : { count: 0, mean: 0, p50: 0, p95: 0, p99: 0, max: 0 };
}

type DisplaySample = { tick: number; interval: number };

/** Display timestamps cover the whole run, even after the detailed stage ring wraps. */
export function displayStats(samples: readonly DisplaySample[]): Stats {
  const times = samples.map(s => s.interval).sort((a, b) => a - b);
  const at = (p: number) => times[Math.round((times.length - 1) * p)]!;
  return { count: times.length, mean: times.reduce((a, b) => a + b, 0) / times.length, p50: at(.5), p95: at(.95), p99: at(.99), max: at(1) };
}

interface Measured {
  boot: BootPhases | null;
  pipelines: WebPipelineCompile[];
  firstFrameMs: number;
  readyMs: number;
  startMs: number;
  tapped: boolean;
  tier: string;
  /** The WebGPU adapter the times were measured on, as the engine's perf report names it (webgpu.ts adapterName). */
  adapter: string;
  seconds: number;
  frames: number;
  ticks: number;
  interval: Stats;
  stalls: DisplaySample[];
  inputs: number;
  work: Stats;
  device: DeviceInfo;
  errors: string[];
}

type PlayerInput = { ms: number; event: object };

function readInputs(file: string, seconds: number): PlayerInput[] {
  const inputs = JSON.parse(readFileSync(file, "utf8"));
  if (!Array.isArray(inputs) || !inputs.length) refuse("--inputs requires a nonempty JSON array of {ms,event}");
  let previous = 0;
  for (const input of inputs) {
    if (!Number.isFinite(input?.ms) || input.ms < previous || input.ms >= seconds * 1000 || typeof input.event?.kind !== "string")
      refuse("--inputs requires ordered {ms,event} within --seconds and a Probe input kind");
    previous = input.ms;
  }
  return inputs;
}

async function measure(d: Driver, url: string, seconds: number, inputs: PlayerInput[]): Promise<Measured> {
  await d.open(url);
  const failed = async () => (await d.eval<string>(FAILED).catch(() => "")) || "";
  // A cold driver may compile for minutes: wait as long as the loading moves.
  let loading = "";
  let drawn = false;
  const opened = performance.now();
  while (!drawn) {
    const seen = await until<{ drawn: boolean; loading: string }>(
      d,
      `(() => { const drawn = typeof __runtime_probe__ === "object" && typeof __runtime_probe__.perf === "function" && (${mark("og:first-frame")}) > 0 || !!(${FAILED}); const loading = ${LOADING}; return drawn || loading !== ${JSON.stringify(loading)} ? { drawn, loading } : null; })()`,
      LOADING_STALL_MS,
    );
    if (!seen) break;
    ({ drawn, loading } = seen);
  }
  const card = await failed();
  if (card) refuse(`the page failed: ${card}`);
  if (!drawn) refuse(`no first frame at ${url} after ${Math.round((performance.now() - opened) / 1000)} s: the loading stood still for ${LOADING_STALL_MS / 1000} s at ${loading || "a page that never answered"}${d.errors().length ? `: ${d.errors()[0]}` : ""}`);
  const firstFrameMs = Math.round(await d.eval<number>(mark("og:first-frame")));
  const readyMs = Math.round(await d.eval<number>(mark("og:ready")));
  // Snapshot before the play gate: warm-up can replace the pipeline counts.
  const boot = await d.eval<BootPhases | null>("__runtime_probe__.boot ?? null");
  const hello = await d.eval<{ tier?: string }>("__runtime_probe__.hello()");
  // The play gate: a real tap passes it (a project with `gate: none` has started already).
  const gated = await until<string>(d, `(${mark("og:start")}) > 0 ? "started" : (document.getElementById("og-gate") && !document.getElementById("og-gate").hidden ? "gate" : "")`, 30_000);
  if (!gated) refuse("the play gate never showed and play never started");
  if (gated === "gate") {
    await d.tap("#og-gate button");
    // The page's failure card (an adapter lost on start, an engine error) or its first console error says why play did not start.
    await until<boolean>(d, `(${mark("og:start")}) > 0 || !!(${FAILED})`, 10_000);
    const after = await failed();
    if (after) refuse(`the page failed after a tap on the play gate: ${after}`);
    if (!(await d.eval<number>(mark("og:start")).catch(() => 0))) refuse(`a tap on the play gate did not start play in 10 s${d.errors().length ? `: ${d.errors()[0]}` : ": the page showed no error"}`);
  }
  const startMs = Math.round(await d.eval<number>(mark("og:start")));
  await sleep(1000);
  await d.eval(`__runtime_probe__.perf("start")`);
  const t0 = await d.eval<number>("__runtime_probe__.tick()");
  const began = performance.now();
  // Publish builds accept player input, never the development command channel.
  for (const { ms, event } of inputs) {
    const wait = began + ms - performance.now();
    if (wait > 0) await sleep(wait);
    if (!await d.eval<boolean>(`__runtime_probe__.input(${JSON.stringify(event)})`)) refuse(`player input at ${ms} ms was rejected`);
  }
  const remaining = began + seconds * 1000 - performance.now();
  if (remaining <= 0) refuse("input delivery exceeded --seconds; increase the measurement duration");
  await sleep(remaining);
  const elapsed = (performance.now() - began) / 1000;
  const t1 = await d.eval<number>("__runtime_probe__.tick()");
  const t = await d.eval<{ json: { displayFrames: number; displaySamples: DisplaySample[]; adapter: string; lines: PerfLine[]; pipelines: WebPipelineCompile[] } }>(`__runtime_probe__.perf("report")`);
  const after = await failed();
  if (after) refuse(`the page failed while playing: ${after}`);
  const samples = t.json.displaySamples;
  if (!samples?.length) refuse(`no display interval recorded in ${seconds} s after the gate`);
  if (samples.length !== t.json.displayFrames) refuse(`display record truncated at ${samples.length} of ${t.json.displayFrames} samples; shorten --seconds`);
  const device = await d.eval<DeviceInfo>(DEVICE_INFO);
  return {
    boot,
    pipelines: t.json.pipelines,
    firstFrameMs,
    readyMs,
    startMs,
    tapped: gated === "gate",
    tier: hello.tier ?? "unknown",
    adapter: t.json.adapter,
    seconds: Math.round(elapsed * 100) / 100,
    frames: samples.length,
    ticks: t1 - t0,
    interval: displayStats(samples),
    stalls: samples.filter(s => s.interval > 50),
    inputs: inputs.length,
    work: lineStats(t.json.lines, "frame work"),
    device,
    errors: d.errors(),
  };
}

// ── the report ────────────────────────────────────────────────────────

interface Finding {
  measure: string;
  where: string;
  detail: string;
  fix: string;
}

/** The first-frame budgets: mid-range Android on 4G 2.0 s, iPhone 13 1.5 s; a desktop browser, Android's. */
const BUDGET_MS: Record<string, number> = { chrome: 2000, safari: 2000, android: 2000, iphone: 1500 };

function findingsOf(kind: string, m: Measured, served: Served): Finding[] {
  const budget = BUDGET_MS[kind]!;
  const findings: Finding[] = [];
  if (m.firstFrameMs > budget)
    findings.push({
      measure: "first frame",
      where: "boot",
      detail: `${m.firstFrameMs} ms from navigation to the first frame, over the ${budget} ms budget`,
      fix: (m.boot?.present ?? 0) > m.firstFrameMs / 2
        ? "first presentation accounts for most of startup; inspect the pipeline timeline and deferred uploads before changing the first group"
        : "keep the first group small (stream the rest), load in `start`, and check the size table of og build --publish",
    });
  if (m.interval.p95 > 16.7)
    findings.push({
      measure: "frame time",
      where: m.tier,
      detail: `p95 display interval ${m.interval.p95} ms (p99 ${m.interval.p99}, max ${m.interval.max}): frames are missed`,
      fix: "fewer draws and particles, less per-tick TypeScript; og run --json names the step and render cost",
    });
  if (m.stalls.length) findings.push({
    measure: "stalls", where: m.tier,
    detail: `${m.stalls.length} display intervals over 50 ms; first at tick ${m.stalls[0]!.tick}`,
    fix: "replay the listed ticks with tracing enabled to identify first-use work or blocking waits",
  });
  if (m.work.p95 > 16.7)
    findings.push({
      measure: "engine work",
      where: m.tier,
      detail: `p95 engine work per frame ${m.work.p95} ms, over a 60 Hz frame`,
      fix: "the tick or the render submission is too heavy for this device",
    });
  if (!m.device.crossOriginIsolated)
    findings.push({
      measure: "isolation",
      where: m.device.isSecureContext ? "headers" : `${served.scheme} at the LAN address`,
      detail: m.device.isSecureContext ? "the page is not cross-origin isolated although COOP/COEP were sent" : "not a secure context, so no cross-origin isolation (and no WebGPU)",
      fix: m.device.isSecureContext ? "a resource is missing CORP or COEP; read device.json's serve headers" : "serve over localhost (Android: adb reverse, which --device android does) or HTTPS with --cert/--key (mkcert)",
    });
  if (m.errors.length)
    findings.push({ measure: "console", where: "page", detail: `${m.errors.length} console error(s); first: ${m.errors[0]}`, fix: "read device.json's errors and fix the first" });
  return findings;
}

function markdown(r: Report): string {
  const m = r.measured;
  const d = m.device;
  const L: string[] = [];
  L.push(`# og run --device: ${r.project}`, "");
  L.push(`${r.date}, ${r.driver}, ${m.tier}. The publish build served at ${r.url}${r.lan.length ? ` (LAN ${r.lan.map((a) => `${r.scheme}://${a}:${r.port}/`).join(", ")})` : ""}, opened cold, ${m.tapped ? "the gate tapped" : "play started automatically"}, then ${m.seconds} s of play timed in the Worker.`, "");
  L.push("## Fixes", "");
  if (r.findings.length === 0) L.push("No finding crossed a threshold.", "");
  else {
    L.push("| Measure | Where | Found | Fix |", "|---|---|---|---|");
    for (const f of r.findings) L.push(`| ${f.measure} | ${f.where} | ${f.detail.replace(/\|/g, "\\|")} | ${f.fix} |`);
    L.push("");
  }
  L.push("## Device", "", "| | |", "|---|---|");
  L.push(`| User agent | ${d.userAgent} |`);
  L.push(`| Platform | ${d.platform}${d.mobile ? ", mobile" : ""} |`);
  L.push(`| Tier | ${m.tier} |`);
  L.push(`| WebGPU adapter | ${m.adapter} |`);
  L.push(`| DPR, viewport, screen | ${d.dpr}, ${d.viewport.width}×${d.viewport.height} CSS px, ${d.screen.width}×${d.screen.height} |`);
  if (d.canvas) L.push(`| Canvas | ${d.canvas.width}×${d.canvas.height} device px |`);
  L.push(`| Cores, memory | ${d.hardwareConcurrency ?? "n/a"}, ${d.deviceMemory === null ? "n/a" : `${d.deviceMemory} GB`} |`);
  L.push(`| Isolated, secure | ${d.crossOriginIsolated ? "yes" : "no"}, ${d.isSecureContext ? "yes" : "no"} |`, "");
  L.push("## Frames", "", "| | count | mean | p50 | p95 | p99 | max |", "|---|---|---|---|---|---|---|");
  for (const [name, s] of [["Display interval (ms)", m.interval], ["Engine work (ms)", m.work]] as const) L.push(`| ${name} | ${s.count} | ${s.mean} | ${s.p50} | ${s.p95} | ${s.p99} | ${s.max} |`);
  L.push("");
  L.push(`First frame ${m.firstFrameMs} ms on ${m.adapter}, ready ${m.readyMs} ms, play started ${m.startMs} ms after navigation; ${m.frames} frames and ${m.ticks} ticks in ${m.seconds} s (${r.fps} fps, ${r.ticksPerSecond} ticks/s).`, "");
  if (m.boot) {
    const { at, pipelines, tracks, ...phases } = m.boot;
    L.push("## Worker startup", "", "| Phase | ms |", "|---|---:|");
    for (const [phase, ms] of Object.entries(phases)) L.push(`| ${phase} | ${ms.toFixed(2)} |`);
    L.push("");
    if (at !== undefined) L.push(`First frame ${at.toFixed(2)} ms from worker start.`, "");
    if (tracks) {
      L.push("Concurrent tracks within the parallel phase (times overlap):", "", "| Track | Start (ms) | End (ms) | Duration (ms) |", "|---|---:|---:|---:|");
      for (const t of Object.values(tracks).sort((a, b) => a.startedMs - b.startedMs)) {
        L.push(`| ${t.track} | ${t.startedMs.toFixed(2)} | ${t.finishedMs.toFixed(2)} | ${t.durationMs.toFixed(2)} |`);
      }
      L.push("");
    }
    if (pipelines) L.push(`Render pipelines: ${pipelines.async} asynchronous, ${pipelines.sync} synchronous, ${pipelines.waited} waited.`, "");
    if (at !== undefined) {
      const last = m.pipelines.filter(p => p.made !== null && p.made <= at && p.how === "async")
        .sort((a, b) => b.made! - a.made!).slice(0, 10);
      if (last.length) {
        L.push("Last asynchronous completions before the first frame, in Worker ms. Engine queue time ends at dispatch. Browser work and Worker callbacks overlap across requests.", "",
          "| Pipeline | Requested | Engine queue | After dispatch | Completed |", "|---|---:|---:|---:|---:|");
        for (const p of last) {
          const queued = p.dispatched == null ? "-" : (p.dispatched - p.asked).toFixed(2);
          const after = p.dispatched == null ? "-" : (p.made! - p.dispatched).toFixed(2);
          L.push(`| ${p.label.replaceAll("|", "\\|")} | ${p.asked.toFixed(2)} | ${queued} | ${after} | ${p.made!.toFixed(2)} |`);
        }
        L.push("");
      }
    }
  }
  if (m.stalls.length) {
    L.push("## Display intervals over 50 ms", "", "| Tick | ms |", "|---:|---:|");
    for (const s of m.stalls) L.push(`| ${s.tick} | ${s.interval.toFixed(2)} |`);
    L.push("");
  }
  L.push("## Served", "", "| Path | COOP | COEP | CORP |", "|---|---|---|---|");
  for (const [path, h] of Object.entries(r.served)) L.push(`| ${path} | ${h["cross-origin-opener-policy"] ?? "-"} | ${h["cross-origin-embedder-policy"] ?? "-"} | ${h["cross-origin-resource-policy"] ?? "-"} |`);
  L.push("");
  return L.join("\n") + "\n";
}

interface Report {
  project: string;
  date: string;
  target: string;
  driver: string;
  url: string;
  scheme: string;
  port: number;
  lan: string[];
  budgetMs: number;
  findings: Finding[];
  uncheckedCount: number;
  fps: number;
  ticksPerSecond: number;
  measured: Measured;
  served: Record<string, Record<string, string>>;
}

async function main(): Promise<number> {
  const dist = opt("--dist");
  const project = opt("--project");
  const target = opt("--device");
  const out = opt("--out");
  const preflight = flag("--preflight");
  const requireChecked = flag("--require-checked");
  if (!target || (!preflight && (!dist || !project || !out)))
    refuse("usage: bun src/node/device.ts --dist <build> --project <root> --device chrome|safari|android[:serial]|iphone[:udid] --out <dir> [--seconds N] [--port P] [--headed] [--chrome <path>] [--cert <pem> --key <pem>] [--host <ip>] [--size WxH] [--json] [--require-checked] (--preflight: only check the options and the target's tools)");
  const [kindRaw, ...rest] = target!.split(":");
  const kind = kindRaw === "ios" ? "iphone" : kindRaw!;
  if (!(kind in BUDGET_MS)) refuse(`--device ${target}: the targets are chrome, safari, android[:serial] and iphone[:udid] (or ios[:udid])`);
  const id = rest.join(":") || null;
  const seconds = Number(opt("--seconds") ?? 5);
  if (!(seconds > 0 && Number.isFinite(seconds))) refuse(`--seconds ${opt("--seconds")}: a positive number of seconds`);
  const inputs = flag("--inputs") ? readInputs(opt("--inputs")!, seconds) : [];
  const [w, h] = (opt("--size") ?? "1280x720").split("x").map(Number);
  if (!(w! > 0 && h! > 0)) refuse(`--size ${opt("--size")}: WxH, as 1280x720`);
  const cert = opt("--cert");
  const key = opt("--key");
  if (!!cert !== !!key) refuse("--cert and --key go together: a PEM certificate and its key (mkcert <LAN address> makes both)");
  if (cert && kind !== "iphone") refuse(`--cert/--key serve HTTPS to the iPhone; --device ${kind} opens the page at localhost, already a secure context`);
  const host = opt("--host");
  if (host !== undefined && kind !== "iphone") refuse(`--host is the address the iPhone opens; --device ${kind} opens the page at localhost`);
  if (host !== undefined && !/^[A-Za-z0-9.:-]+$/.test(host)) refuse(`--host ${host}: an IP address (or a host name) of this machine`);
  for (const f of [cert, key]) if (f && !existsSync(f)) refuse(`no file ${f}`);
  const tls = cert && key ? { cert: readFileSync(cert, "utf8"), key: readFileSync(key, "utf8") } : null;
  // The target's tools, before og spends a build on it.
  if (kind === "chrome") findChrome();
  else if (kind === "android" && !Bun.which("adb")) refuse(NO_ADB);
  else if ((kind === "iphone" || kind === "safari") && (process.platform !== "darwin" || !Bun.which("safaridriver"))) refuse(NO_SAFARIDRIVER);
  if (preflight) return 0;
  if (!existsSync(join(dist!, "index.html"))) refuse(`${dist} has no index.html: og run --device builds it with og build --publish`);

  // Only the iPhone reaches the server over the network; chrome and safari
  // open it at 127.0.0.1 and android at its own localhost, which adb reverse
  // brings here.
  const served = serveBuild(resolve(dist!), Number(opt("--port") ?? 0), tls, kind === "iphone" ? "0.0.0.0" : "127.0.0.1");
  onExit(() => served.stop());
  const lanFound = kind === "iphone" ? lanAddresses() : [];
  const lan = lanFound.map((a) => a.address);
  process.stderr.write(`og run --device: serving ${dist} at ${served.scheme}://127.0.0.1:${served.port}/${lan.map((a) => `, ${served.scheme}://${a}:${served.port}/`).join("")} (COOP/COEP)\n`);
  let driver: Driver | null = null;
  try {
    let url = `${served.scheme}://127.0.0.1:${served.port}/`;
    if (kind === "chrome") driver = await launchChrome(w!, h!);
    else if (kind === "safari") driver = await connectSafari({ mac: true, size: [w!, h!] });
    else if (kind === "android") {
      const a = await connectAndroid(id, served.port, served.scheme);
      driver = a.driver;
      url = a.url;
    } else {
      const chosen = host ?? lanFound[0]?.address;
      if (!chosen) refuse("no LAN address: join the iPhone's Wi-Fi network, or pass --host <ip>");
      url = `${served.scheme}://${chosen}:${served.port}/`;
      process.stderr.write(
        `og run --device: the iPhone opens ${url} (${host ? "--host" : `${lanFound[0]!.iface}; --host <ip> names another`})${tls ? `; the certificate has to name ${chosen}` : ""}\n`,
      );
      if (!tls) process.stderr.write("og run --device: an http LAN page is not a secure context on the iPhone (no isolation, and no WebGPU, which needs a secure context: the game will not start); --cert/--key serve HTTPS\n");
      driver = await connectSafari({ mac: false, udid: id });
    }
    const opened = driver;
    onExit(() => opened.close());
    const m = await measure(driver, url, seconds, inputs);
    if (kind === "chrome" && (m.device.viewport.width !== w || m.device.viewport.height !== h))
      refuse(`Chrome viewport ${m.device.viewport.width}x${m.device.viewport.height} differs from requested ${w}x${h}`);
    const findings = findingsOf(kind, m, served);
    const software = /\(software\)|swiftshader|llvmpipe|lavapipe/i.test(m.adapter);
    const uncheckedCount = software ? 1 : 0;
    const report: Report = {
      project: basename(resolve(project!)),
      date: new Date().toISOString().slice(0, 10),
      target: target!,
      driver: driver.name,
      url,
      scheme: served.scheme,
      port: served.port,
      lan,
      budgetMs: BUDGET_MS[kind]!,
      findings,
      uncheckedCount,
      fps: Math.round((m.frames / m.seconds) * 10) / 10,
      ticksPerSecond: Math.round((m.ticks / m.seconds) * 10) / 10,
      measured: m,
      served: served.sent,
    };
    const dir = resolve(out!);
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, "device.json"), JSON.stringify(report, null, 1) + "\n");
    writeFileSync(join(dir, "report.md"), markdown(report));
    if (software) process.stderr.write(`og run --device ${target}: software adapter (${m.adapter}); GPU timings and frames are unchecked\n`);
    if (flag("--json")) process.stdout.write(JSON.stringify({ project: report.project, target, tier: m.tier, adapter: m.adapter, firstFrameMs: m.firstFrameMs, interval: m.interval, findings: findings.length, uncheckedCount, report: join(dir, "report.md") }) + "\n");
    else
      process.stdout.write(
        `og run --device ${target}: ${m.tier} on ${m.adapter}, first frame ${m.firstFrameMs} ms, frame p50 ${m.interval.p50} / p95 ${m.interval.p95} / p99 ${m.interval.p99} ms; ${findings.length} finding(s)${uncheckedCount > 0 ? "; unchecked (software adapter)" : ""}; ${join(dir, "report.md")}\n`,
      );
    return requireChecked && uncheckedCount > 0 ? 1 : 0;
  } finally {
    await cleanUp();
  }
}

if (import.meta.main) {
  // The signal's exit code (130 SIGINT, 143 SIGTERM, 129 SIGHUP) once one came: the run's
  // own failure, which the cleanup provokes, is not reported over it.
  let signalled = 0;
  const leave = (code: number) => void cleanUp().then(() => process.exit(signalled || code));
  const signals = process as unknown as { on(event: "SIGINT" | "SIGTERM" | "SIGHUP", listener: () => void): void };
  for (const [sig, code] of [
    ["SIGINT", 130],
    ["SIGTERM", 143],
    ["SIGHUP", 129],
  ] as const)
    signals.on(sig, () => {
      // A second one (og passes on the terminal's Ctrl-C, which reached this
      // process too) waits for the same cleanup; 20 s is its limit.
      if (signalled) return;
      signalled = code;
      process.stderr.write(`og run --device: ${sig}, undoing the run's setup\n`);
      setTimeout(() => process.exit(code), 20_000);
      leave(code);
    });
  main().then(
    (code) => leave(code),
    (e) => {
      if (!signalled) process.stderr.write(`og run --device: ${e instanceof Refusal ? e.message : e instanceof Error ? (e.stack ?? e.message) : String(e)}\n`);
      leave(1);
    },
  );
}
