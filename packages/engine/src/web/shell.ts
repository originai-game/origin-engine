// Main-thread browser shell: owns the canvas (transferred to the engine Worker
// as OffscreenCanvas), pumps input via SharedArrayBuffer ring (fallback postMessage),
// mirrors UI a11y, and bridges pointer-lock / fullscreen / DPR / display pacing.

import type { ProjectStartup } from "../../types/index.d.ts";
import { writeRing, type InjectedInput } from "./input.ts";
import type { CursorImage } from "../runtime.ts";
import type { TextEntry, TextTarget } from "./text-input.ts";
import type { A11yMirror, A11yUpdate } from "./a11y.ts";
import { playHaptics, type HapticPulse } from "./haptics.ts";
import { playRumble, type RumbleRequest } from "./gamepad.ts";
import type { RpcRings } from "./rpc-ring.ts";
import type { PlatformCall, PlatformHost, PlatformNotice } from "../platform-local.ts";
import type { BootPhases } from "./worker/state.ts";
import type { Start } from "./worker/messages.ts";
import type { TraceDocument } from "../trace.ts";
import { bootWorker, type HostError, type Ready } from "./shell/boot.ts";
import { FrameDeadline } from "./shell/deadline.ts";
import { DisplayClock } from "./shell/display.ts";
import { wireInput } from "./shell/input.ts";
import { PlatformBridge, type RoomHost } from "./shell/platform.ts";
import type { ServerCall, ServerHost } from "../server-host.ts";
import type { SessionProvider } from "../provider.ts";
import type { RoomHostOp } from "../../types/internal.d.ts";
import { Presentation } from "./shell/presentation.ts";
import { Requests } from "./shell/requests.ts";
import { pagePreferences, pixelSize, viewportExtremes } from "./shell/viewport.ts";

export { BOOT_DEADLINE_MS, type HostError, type Ready } from "./shell/boot.ts";
export { webGpuMissing } from "./webgpu.ts";
export { FRAME_DEADLINE_MS } from "./shell/deadline.ts";
export { releaseHeld } from "./shell/input.ts";
export type { RoomHost } from "./shell/platform.ts";
export { PAGE_PREFERENCES, pagePreferences, pixelSize, storedLowPower, viewportExtremes, watchPixelRatio } from "./shell/viewport.ts";
export { LANES_MAX_THREADS, laneChoice } from "./lanes.ts";

export interface ShellOptions {
  /** The play surface. Its pixel size is set from its CSS size and the device pixel ratio. */
  readonly canvas: HTMLCanvasElement;
  /** Experimental: present a detached Worker canvas through the page's bitmaprenderer. */
  readonly bitmapPresentation?: boolean;
  /** The game's engine Worker (a module Worker whose entry calls startWorker). */
  readonly worker: Worker;
  /** URLs of the wasm-bindgen glue (origin-engine.js) and module (origin-engine_bg.wasm), as the Worker resolves them. */
  readonly glue: string;
  readonly wasm: string;
  /**
   * The lanes variant's glue and module (origin-engine-lanes.js and
   * origin-engine-lanes_bg.wasm) and its size in bytes, when the build ships
   * one: the shell runs it when the page is cross-origin isolated and the
   * device has the cores for it (laneChoice).
   */
  readonly lanes?: { readonly glue: string; readonly wasm: string; readonly bytes?: number };
  /** Explicit async capability sidecars (`og-cap-*.wasm`, StartMessage `capabilities`). */
  readonly capabilities?: Start["capabilities"];
  /** A replay seed; omitted is GameDesc.seed. */
  readonly seed?: number;
  /** Tick and render with the display (default true); false leaves ticks to `call("advance", n)`. */
  readonly autoplay?: boolean;
  /** The URL base (as the Worker resolves it) whose `cooked/` bundle the Worker fetches before the engine starts. */
  readonly root?: string;
  /**
   * The integrity of `<root>/cooked/bundle.ogb` (`sha384-…`) when `root` is
   * an asset base on another origin: the
   * Worker fetches the manifest against it and every other file against
   * the manifest's own integrity.
   */
  readonly rootIntegrity?: string;
  /** The content base og.load.data reads catalogs from (guide loading §14), an https URL; omitted: a data load fails `unavailable`. */
  readonly content?: string;
  /** The content base comes later (setContent, once a Player's hello named it or did not); og.load.data loads wait for it. */
  readonly contentLater?: boolean;
  /** What carries the rooms comes later: the page always calls setRooms, with null for none; a room the game asks for before then waits for it. */
  readonly roomsLater?: boolean;
  /** The Basis transcoder's script and module URLs (as the Worker resolves them). */
  readonly basis?: { readonly js: string; readonly wasm: string };
  /** The rav1d AV1 fallback's module URL (as the Worker resolves it), fetched only where WebCodecs cannot decode AV1. */
  readonly av1?: string;
  /** The decoder Workers' scripts on the page's origin (StartMessage `decoders`); each absent starts from a `blob:` copy. */
  readonly decoders?: { readonly audio?: string; readonly av1?: string };
  /** Checked normalized startup data, shared with CreateOptions.project. */
  readonly project?: ProjectStartup;
  /** Boot progress, 0 to 1, with the stage (`wasm`, `bundle`, `fetch`, `transcode`, `ready`). */
  /** `count`: with `present`, the first frame's pipelines ready of those requested. */
  readonly onProgress?: (value: number, stage: string, fraction?: number, count?: readonly [number, number]) => void;
  /** A stage of a long build the game reported (og.loading.stage), from the boot on. */
  readonly onStage?: (fraction: number, label: string) => void;
  /** The canvas shows the game's loading screen: the page takes its own down. */
  readonly onCover?: () => void;
  /** The loading screen came off (the opening's, a scene's or a level's). */
  readonly onRevealed?: () => void;
  /** The highest device pixel ratio the canvas is drawn at (default 2). */
  readonly dprCap?: number;
  /** Bytes the boot fetches (the wasm, the cooked bundle), so progress is the bytes received. */
  readonly expect?: { readonly wasm?: number; readonly cooked?: number };
  /** Lines of the engine's log and the Worker's console. */
  readonly onLog?: (lines: readonly string[]) => void;
  /** The engine failed after it was ready (a trap, a Rust panic, a failing system, a hang): the line to show and what it was. */
  readonly onCrash?: (message: string, error: HostError) => void;
  /** The first frame was rendered. */
  readonly onFirstFrame?: () => void;
  /**
   * The clock pauses (`true`) while a video waits for its frame or a menu or timeline
   * reveals a scene that is still loading. Hide any loading sign when play resumes (`false`).
   */
  readonly onBuffering?: (on: boolean) => void;
  /** Without autoplay, take one tick before the first frame (the first screen behind a play gate). */
  readonly prime?: boolean;
  /** The locale og.i18n is asked for; default: `navigator.language`. */
  readonly locale?: string;
  /** What answers og.platform's calls; default: the browser's own storage (`setPlatform` changes it, a Player bridge for instance). */
  readonly platform?: PlatformHost;
  /** Record the run's trace from the boot on, the boot scene's loads included (`trace()` reads it; `trace("start")` begins one later). */
  readonly trace?: boolean;
  /** Record the played frames for field telemetry (`call("telemetry")` takes them binned: shell/telemetry.ts FrameStats). */
  readonly telemetry?: boolean;
  /** Fork s60: project.ts `publish { pipelines }` (src/web/worker/device.ts `choose`): `sync`, `async` or `prewarm`; absent: auto, picked at the adapter. */
  readonly pipelines?: "sync" | "async" | "prewarm";
  /**
   * A test harness's: `compat` makes the renderer for its compatibility tier (og-render `Tier::Compat`,
   * compatibility mode's limits and ceiling) on any adapter, so that tier's frames can be judged on a
   * browser whose compatibility device cannot present. The same renderer; no game sets it.
   */
  readonly renderTier?: "compat";
  /** A file of the bundle did not arrive, at the boot or later: its path under `cooked/` and why (`http_<status>`, `timeout`, `network`). */
  readonly onLoadFailure?: (failure: { readonly file: string; readonly reason: string }) => void;
  /**
   * Ask the browser for the low-power GPU adapter (og.render's PowerPreference
   * lowPower). Omitted: what the player chose last on this page
   * (og.render.setDisplay's powerPreference, kept in the page's storage under
   * `displayKey`), else high performance.
   */
  readonly lowPower?: boolean;
  /** The storage key the player's power preference is kept under (default: `og.display:<path>`). */
  readonly displayKey?: string;
}

/**
 * The engine Worker as the page holds it. Its concerns live under shell/:
 * the boot (boot.ts), the calls and probe requests waiting for an answer
 * (requests.ts), the frame deadline (deadline.ts), the page's input
 * (input.ts), what a frame's answer asks of the page (presentation.ts),
 * og.platform and the rooms (platform.ts), what the shell measures of
 * the page (viewport.ts), and the display's refresh and frames (display.ts).
 */
export class Shell {
  readonly worker: Worker;
  readonly tier: string;
  /** `ring` when input crosses through the SharedArrayBuffer, `message` otherwise. */
  readonly transport: "ring" | "message";
  /** What the Worker reported at start. */
  readonly ready: Ready;
  /** Where the Worker's boot went (worker.ts BootPhases), once the first frame is drawn. */
  boot: BootPhases | null = null;
  readonly #requests: Requests;
  readonly #deadline = new FrameDeadline();
  readonly #presentation: Presentation;
  readonly #platform: PlatformBridge;
  readonly #listeners: Array<() => void> = [];
  /** The display's refresh and frames, followed once the shell started. */
  #display: DisplayClock | undefined;
  #onLog: ShellOptions["onLog"];
  #onCrash: ShellOptions["onCrash"];
  #onFirstFrame: ShellOptions["onFirstFrame"];
  #onLoadFailure: ShellOptions["onLoadFailure"];
  #onProgress: ShellOptions["onProgress"];
  #onStage: ShellOptions["onStage"];
  #onCover: ShellOptions["onCover"];
  #onRevealed: ShellOptions["onRevealed"];
  #onBuffering: ShellOptions["onBuffering"];
  #ring: SharedArrayBuffer | undefined;
  #dprCap = 2;
  #bitmap: ImageBitmapRenderingContext | undefined;
  #playing = false;
  /** The hidden textarea that takes the page's text for the UI's focused field (text-input.ts). */
  #text: TextEntry | undefined;
  /** The DOM mirror of the UI's accessibility tree (a11y.ts). */
  #a11y: A11yMirror | undefined;
  /** The viewport last sent to the Worker (the page's preferences are re-read into it when they change). */
  #viewport: Record<string, unknown> = {};
  /** What stopped the engine, once something did. */
  #error: HostError | null = null;
  /** The canvas's CSS box, safe area and covered region as the page last laid it out: what a DPR change resizes again. */
  #layout: { width: number; height: number; safeArea?: Record<string, number>; covered?: Record<string, number> } | null = null;
  /** Deduplication key for the last `"resize"` message posted to the Worker. */
  #lastResizeKey: string | null = null;

  private constructor(worker: Worker, ready: Ready, rpc: RpcRings | undefined, canvas: HTMLCanvasElement, displayKey: string) {
    this.worker = worker;
    this.tier = ready.tier;
    this.transport = ready.transport;
    this.ready = ready;
    const post = (message: Record<string, unknown>) => worker.postMessage(message);
    this.#requests = new Requests(worker, rpc);
    this.#presentation = new Presentation(canvas, post, displayKey);
    this.#platform = new PlatformBridge(post, () => this.#deadline.tick, (on) => this.play(on));
    worker.addEventListener("message", (e: MessageEvent) => {
      const m = e.data as { type: string; id?: number; value?: unknown; error?: string; frame?: string; lines?: string[]; message?: string };
      if (m.type === "bitmap" && this.#bitmap) {
        const image: ImageBitmap = e.data.image;
        try {
          if (image.width === canvas.width && image.height === canvas.height) this.#bitmap.transferFromImageBitmap(image);
          else image.close();
        } catch (cause) {
          image.close();
          worker.terminate();
          const message = `bitmap presentation failed: ${String(cause)}`;
          this.#crashed(message, { kind: "error", message, tick: this.#deadline.tick, lane: null, location: null });
          return;
        }
        post({ type: "bitmap-consumed" });
        return;
      }
      if (m.type === "log" && m.lines) {
        this.#onLog?.(m.lines);
        return;
      }
      if (m.type === "crash") {
        const message = m.message ?? "the engine stopped";
        const error = (m as unknown as { error?: HostError }).error ?? { kind: "error", message, tick: this.#deadline.tick, lane: null, location: null };
        this.#crashed(message, error);
        return;
      }
      if (m.type === "load-failure") {
        this.#onLoadFailure?.(m as unknown as { file: string; reason: string });
        return;
      }
      if (m.type === "canvas-lost") {
        this.#replaceCanvas();
        return;
      }
      if (m.type === "vsync") {
        this.#display?.want();
        return;
      }
      if (m.type === "beat") {
        this.#deadline.beat((m as { tick?: number | null }).tick);
        return;
      }
 // the stages after "ready" (the first tick, the first frame's pipelines) move the bar too.
      if (m.type === "progress") {
        const p = m as unknown as { value?: number; stage?: string; fraction?: number; count?: [number, number] };
        this.#onProgress?.(p.value ?? 0, p.stage ?? "", p.fraction, p.count);
        return;
      }
 // the game's own loading stages (its loading screen's, after the engine's).
      if (m.type === "cover") return this.#onCover?.();
      if (m.type === "og-stage") {
        const p = m as unknown as { what?: string; fraction?: number; label?: string };
        if (p.what === "revealed") this.#onRevealed?.();
        else this.#onStage?.(p.fraction ?? 0, p.label ?? "");
        return;
      }
 // the pipelines' counts when the warm-up ends, over the first frame's.
      if (m.type === "pipelines") {
        const stats = (m as { stats?: BootPhases["pipelines"] }).stats;
        if (stats) this.boot = { ...(this.boot ?? {}), pipelines: stats };
        return;
      }
      if (m.type === "frame") {
        this.boot = (m as { boot?: BootPhases }).boot ?? null;
        this.#onFirstFrame?.();
        return;
      }
      if (m.type === "text") {
        this.#text?.update((m as unknown as { target: TextTarget | null }).target);
        return;
      }
      if (m.type === "haptics") {
        playHaptics((m as unknown as { patterns: HapticPulse[][] }).patterns);
        return;
      }
      if (m.type === "rumble") {
        playRumble((m as unknown as { rumble: RumbleRequest[] }).rumble);
        return;
      }
      if (m.type === "copy") {
        this.#text?.copied((m as unknown as { text: string }).text);
        return;
      }
      if (m.type === "a11y") {
        this.#a11y?.update((m as unknown as { update: A11yUpdate }).update);
        this.#text?.relabel();
        return;
      }
      if (m.type === "cursor") {
        const c = m as unknown as { cursor: string; image?: CursorImage | null };
        this.#presentation.cursor(c.cursor || "default", c.image ?? null);
        return;
      }
      if (m.type === "pointer-lock") {
        const ask = m as unknown as { wanted: boolean; raw?: boolean };
        this.#presentation.want(ask.wanted === true, ask.raw !== false);
        return;
      }
      if (m.type === "buffering") {
        this.#onBuffering?.((m as unknown as { on: boolean }).on === true);
        return;
      }
      if (m.type === "page") {
        this.#presentation.page(m as unknown as { fullscreen?: boolean; lowPower?: boolean });
        return;
      }
      if (m.type === "rpc" && m.frame !== undefined) {
        this.#requests.answer(m.frame);
        return;
      }
      if (m.type === "room") {
        this.#platform.rooms((m as unknown as { ops: RoomHostOp[] }).ops ?? []);
        return;
      }
      if (m.type === "shared") {
        const ask = m as unknown as { request: number; world: string; reconnect: boolean };
        this.#platform.session(ask.request, ask.world, ask.reconnect);
        return;
      }
      if (m.type === "platform") {
        this.#platform.calls((m as unknown as { calls: PlatformCall[] }).calls ?? []);
        return;
      }
      if (m.type === "platform-poll") {
        this.#platform.pollPlatform((m as unknown as { tick?: number }).tick);
        return;
      }
      if (m.type === "server") {
        this.#platform.serverCalls((m as unknown as { calls: ServerCall[] }).calls ?? []);
        return;
      }
      if (m.type === "server-poll") {
        this.#platform.pollServer((m as unknown as { tick?: number }).tick);
        return;
      }
      if (m.type !== "result" || m.id === undefined) return;
      this.#requests.result(m.id, m.error === undefined ? undefined : new Error(m.error), m.value);
    });
  }

  /** Start the engine in the Worker and wire the page's input to it. */
  static async start(options: ShellOptions): Promise<Shell> {
    const { canvas, worker } = options;
    const bitmap = options.bitmapPresentation ? canvas.getContext("bitmaprenderer") : undefined;
    if (bitmap === null) {
      worker.terminate();
      throw new Error("bitmap presentation requires a bitmaprenderer canvas");
    }
    const { ready, platformCalls, canvasLost, ring, rpc, dpr, displayKey, unfollowRange } = await bootWorker(options);
    const shell = new Shell(worker, ready, rpc, canvas, displayKey);
    shell.#bitmap = bitmap;
    shell.#ring = ring;
    shell.#dprCap = options.dprCap ?? 2;
    shell.#onLog = options.onLog;
    shell.#onCrash = options.onCrash;
    shell.#onFirstFrame = options.onFirstFrame;
    shell.#onLoadFailure = options.onLoadFailure;
    shell.#onProgress = options.onProgress;
    shell.#onStage = options.onStage;
    shell.#onCover = options.onCover;
    shell.#onRevealed = options.onRevealed;
    shell.#onBuffering = options.onBuffering;
    shell.#playing = options.autoplay ?? true;
    shell.#viewport = { width: canvas.clientWidth || canvas.width / dpr, height: canvas.clientHeight || canvas.height / dpr, dpr, coarsePointer: globalThis.matchMedia?.("(pointer: coarse)").matches ?? false };
    shell.#layout = { width: shell.#viewport["width"] as number, height: shell.#viewport["height"] as number };
    shell.#deadline.start({
      playing: () => shell.#playing,
      stopped: () => shell.#requests.stopped !== null,
      hung: (message, error) => {
        shell.#crashed(message, error);
        shell.worker.terminate();
      },
    });
    shell.setPlatform(options.platform ?? shell.#platform.platform);
    for (const calls of platformCalls) shell.#platform.calls(calls);
    if (canvasLost) shell.#replaceCanvas();
    const wired = wireInput(canvas, {
      send: (e) => shell.#send(ring, e),
      post: (message) => shell.worker.postMessage(message),
      viewport: () => shell.#viewport,
      stopped: () => shell.#requests.stopped !== null,
      resized: () => {
        const l = shell.#layout;
        if (l) shell.resize(l.width, l.height, l.safeArea, l.covered);
      },
      presentation: shell.#presentation,
      listeners: shell.#listeners,
    });
    shell.#a11y = wired.mirror;
    shell.#text = wired.text;
    shell.#listeners.push(unfollowRange);
    shell.#display = new DisplayClock((message) => shell.worker.postMessage(message), () => shell.#playing && shell.#error === null, shell.#listeners);
    return shell;
  }

  /**
   * Call one probe member (JSON-RPC 2.0) through the request ring when the
   * page is cross-origin isolated, else through postMessage. Resolves with
   * the member's result (a probe refusal is `false` or `null`); rejects
   * with the JSON-RPC error's message, its `code` on the error. A `capture` resolves once its
   * readback has landed (the Worker retries it on the following frames).
   */
  probe(method: string, params: Record<string, unknown> = {}): Promise<unknown> {
    return this.#requests.probe(method, params);
  }

  /**
   * The run's trace in the Chrome trace format, as `og run --trace` writes it natively (src/trace.ts):
   * buffered in the engine Worker, taken here. `take` (the default) answers the document so far (null
   * when no trace is recorded), `start` begins one (`ShellOptions.trace` starts one at the boot),
   * `stop` ends it.
   */
  trace(action: "take" | "start" | "stop" = "take"): Promise<TraceDocument | null | boolean> {
    return this.call("trace", action) as Promise<TraceDocument | null | boolean>;
  }

  /**
   * The engine's performance record (guide perf), kept in the engine Worker: `start` begins a
   * fresh one, `stop` ends it, `report` (the default) answers `{ json, text }` so far, each line
   * flagged against `budgets` (line name to milliseconds). False when the module cannot record.
   */
  perf(action: "report" | "start" | "stop" = "report", budgets: Record<string, number> = {}): Promise<{ json: unknown; text: string } | boolean> {
    return this.call("perf", action, budgets) as Promise<{ json: unknown; text: string } | boolean>;
  }

  /** Saves the trace so far as a JSON file the browser downloads (`name`, default `trace.json`): open it in Perfetto. False when none is recorded. */
  async saveTrace(name = "trace.json"): Promise<boolean> {
    const doc = await this.trace("take");
    if (!doc || typeof doc !== "object") return false;
    const url = URL.createObjectURL(new Blob([JSON.stringify(doc)], { type: "application/json" }));
    const a = Object.assign(document.createElement("a"), { href: url, download: name });
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    return true;
  }

  /** Call the engine in the Worker: `advance`, `command`, `hash`, `frame`, or `probe` with a member name. */
  call(method: string, ...args: unknown[]): Promise<unknown> {
    return this.#requests.call(method, args);
  }

  /**
   * What carries og.platform's rooms from now on (og.platform.roomInfo's `host`); null for
   * none, where roomCreate and roomJoin are refused. A host already carrying a room keeps it
   * until its `left`: the engine is told the new host only for its next room. `link` is the room
   * a Play link named (`?room=<id>`, the play page passes it): the engine joins it once, itself,
   * as soon as a host carries rooms (og.RoomJoined answers, as for roomJoin; with none it says
   * this page carries no rooms), and og.platform.roomInfo's `link` names it.
   */
  setRooms(host: RoomHost | null, link?: string): void {
    this.#platform.setRooms(host, link);
  }

  /**
   * What hosts og.shared's sessions from now on (og.shared.status's `host`): asked for a world
   * server and a token each time the engine connects. Null for none, where og.shared.join ends
   * with og.SharedLeft `unavailable`.
   */
  setSessions(provider: SessionProvider | null): void {
    this.#platform.setSessions(provider);
  }

  /** How the page pauses the game for its platform host (ticks and audio, as its own pause does); default: the clock alone. */
  onPlatformPause(pause: (on: boolean) => void): void {
    this.#platform.onPause(pause);
  }

  /** Unasked platform input (a Player's pushed notice): applied at the next tick's start as og.PlatformNotice. */
  notify(notice: PlatformNotice): void {
    this.#platform.notify(notice);
  }

  /** og.load.data's content base, for a shell started with `contentLater`: an https directory, or undefined for none. */
  setContent(base: string | undefined): void {
    this.worker.postMessage({ type: "content", base: base ?? "" });
  }

  /** What answers og.platform's calls from now on (og.platform.info reports its host and capabilities). */
  setPlatform(host: PlatformHost): void {
    this.#platform.setPlatform(host);
  }

  /** What answers og.server's calls from now on (standalone HTTP/WebSocket game server or null for none). */
  setServer(host: ServerHost | null): void {
    this.#platform.setServer(host);
  }

  /** What stopped the engine (a panic, an error, a hang), or null while it runs. */
  get error(): HostError | null {
    return this.#error;
  }

  /** The engine failed: nothing waits for an answer it will not give, and the page hears why once. */
  #crashed(message: string, error: HostError): void {
    if (this.#error) return;
    this.#error = error;
    this.#requests.stop(`the engine stopped: ${message}`);
    this.#deadline.stop();
    this.#onCrash?.(message, error);
  }

  /** The browser lost the canvas with the GPU device: the Worker gets another. */
  #replaceCanvas(): void {
    const canvas = this.#presentation.replaceCanvas();
    this.worker.postMessage({ type: "canvas", canvas }, [canvas]);
  }

  /** Start or stop ticking with the display. */
  play(on: boolean): void {
    this.#playing = on;
    this.#deadline.restart();
    this.worker.postMessage({ type: "play", on });
    this.#display?.wake();
  }

  /** The play gate had the player's first press, which the loading component asked for (LoadingView.waiting). */
  pressed(): void {
    this.worker.postMessage({ type: "pressed" });
  }

  /**
   * A user gesture outside the canvas (the play gate's click, Enter or
   * Space): a pointer lock the game already wants is asked for with it, so
   * the click that starts the game also takes the lock instead of waiting
   * for the next one on the canvas. A lock not wanted asks nothing.
   */
  gesture(): void {
    this.#presentation.press();
  }

  /** Whether the clock ticks with the display (the last `play`). */
  get playing(): boolean {
    return this.#playing;
  }

  /**
   * The canvas was laid out at `cssWidth`×`cssHeight`: resize the render
   * target (device pixels, with the DPR cap) and tell the UI its viewport,
   * with the page's own control over the canvas (`covered`, Viewport.covered:
   * the shell's Back) that anchored groups keep out of.
   */
  resize(cssWidth: number, cssHeight: number, safeArea?: Record<string, number>, covered?: Record<string, number>): { width: number; height: number; dpr: number } {
    this.#presentation.placeCanvas();
    this.#layout = { width: cssWidth, height: cssHeight, ...(safeArea ? { safeArea } : {}), ...(covered ? { covered } : {}) };
    const size = pixelSize(cssWidth, cssHeight, globalThis.devicePixelRatio || 1, this.#dprCap);
    if (this.#bitmap) {
      const { canvas } = this.#bitmap;
      if (canvas.width !== size.width) canvas.width = size.width;
      if (canvas.height !== size.height) canvas.height = size.height;
    }
    const viewport = {
      width: cssWidth,
      height: cssHeight,
      dpr: size.dpr,
      ...(safeArea ? { safeArea } : {}),
      // svh and lvh: as the browser's bar shows and hides, the canvas (dvh)
      // follows it between these.
      ...viewportExtremes(cssWidth, cssHeight),
      ...(covered ? { covered } : {}),
      coarsePointer: globalThis.matchMedia?.("(pointer: coarse)").matches ?? false,
    };
    this.#viewport = viewport;
    const fullViewport = { ...viewport, ...pagePreferences() };
    const resizeKey = `${size.width}x${size.height}:${JSON.stringify(fullViewport)}`;
    if (resizeKey !== this.#lastResizeKey) {
      this.#lastResizeKey = resizeKey;
      this.worker.postMessage({ type: "resize", width: size.width, height: size.height, viewport: fullViewport });
    }
    return size;
  }

  /** The DOM mirror of the UI's accessibility tree (a11y.ts). */
  get a11y(): A11yMirror | undefined {
    return this.#a11y;
  }

  /** Deliver one event as page input (the ring when isolated, else a message). */
  inject(event: InjectedInput): void {
    this.#send(this.#ring, event);
  }

  #send(ring: SharedArrayBuffer | undefined, event: InjectedInput): void {
    if (ring) writeRing(ring, event);
    else this.worker.postMessage({ type: "input", event });
  }

  /** Remove the page listeners and stop the Worker. */
  dispose(): void {
    this.#deadline.stop();
    this.#requests.stop("the shell was disposed");
    this.#platform.dispose();
    for (const off of this.#listeners.splice(0)) off();
    this.worker.terminate();
  }
}
