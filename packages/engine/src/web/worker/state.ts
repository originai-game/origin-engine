// What the engine Worker (worker.ts) keeps between frames, one object per
// concern, each with its own state and nothing of another's: where the boot
// went (BootClock), what the page was last told (PageRelay), the run's
// trace (EngineTrace) and the probe
// requests waiting for an answer (ProbeRequests). startWorker holds the run
// itself: the engine, the clock and the frame loop.

import { boundHost, type CursorImage, type Engine } from "../../runtime.ts";
import type { WebPipelineCompile } from "../../../types/internal.d.ts";
import { decodeWire } from "../../runtime/wire.ts";
import { Trace, unixMs, type TraceDocument } from "../../trace.ts";
import type { BootTrackId, TrackTiming } from "../dag-boot.ts";
import { currentDevice, GPU_STALL_MS, named, type PipelineChoice, type PipelineStats } from "./device.ts";
import { readFrames, writeFrame, type RpcRings } from "../rpc-ring.ts";

/** A message to the shell. */
type Post = (message: Record<string, unknown>) => void;

/**
 * Where the boot went, ms on the Worker's clock: each phase's duration, in
 * order (`parallel`: concurrent startup and host setup, with overlapping
 * `tracks` relative to the DAG start; `bundle`: install the staged first group;
 * `create`: the engine and
 * the game's declarations; `attach`: the renderer created on the canvas;
 * `transcode`: the Basis textures; `prime`: the tick behind the gate;
 * `settle`: the ticks that applied the platform's answers behind the gate;
 * `present`: the first frame rendered, its pipelines compiled), and `at`,
 * the Worker's time at the first frame from its own start.
 */
export type BootPhases = Partial<Record<"parallel" | "bundle" | "create" | "attach" | "transcode" | "prime" | "settle" | "present", number>> & {
  tracks?: Readonly<Record<BootTrackId, TrackTiming>>;
  at?: number;
  /** Fork s60: the render pipelines made each way (device.ts `pipelineStats`), at the first frame and again when the warm-up ends or play stops it, with the mode chosen and why (`auto`'s pick). */
  pipelines?: PipelineStats & Partial<PipelineChoice>;
};

/** Where the boot went (BootPhases): each phase ends where the next begins. */
export class BootClock {
  readonly phases: BootPhases = {};
  #at = performance.now();

  /** The first phase begins now. */
  restart(): void {
    this.#at = performance.now();
  }

  /** Phase `name` ends now (a phase entered twice adds up). */
  phase(name: Exclude<keyof BootPhases, "at" | "pipelines" | "tracks">): void {
    const now = performance.now();
    this.phases[name] = Math.round((this.phases[name] ?? 0) + now - this.#at);
    this.#at = now;
    console.info(`[og] boot stage "${name}" done in ${this.phases[name]} ms`);
  }

  /** The first frame's message: the phases, when it was drawn and the pipelines made for it. */
  firstFrame(pipelines: BootPhases["pipelines"]): Record<string, unknown> {
    const at = Math.round(performance.now());
    console.info(`[og] first frame at ${at} ms`);
    return { type: "frame", first: true, boot: { ...this.phases, at, pipelines } };
  }
}

/**
 * What a frame's answer tells the shell, each only when it changed: the UI's
 * focused text control (text-input.ts), the accessibility tree (a11y.ts), the
 * pointer's shape, og.PointerLock.wanted, the page asks (fullscreen, the
 * power preference for the next load) and whether streamed footage holds the
 * clock (buffering); a copy, haptics and
 * rumble whenever the frame has them.
 */
type TextTarget = NonNullable<ReturnType<Engine["frame"]>["text"]>;

function sameTextTarget(a: TextTarget | null, b: TextTarget | null): boolean {
  if (a === b) return true;
  if (!a || !b) return false;
  return (
    a.path === b.path &&
    a.multiline === b.multiline &&
    a.selection === b.selection &&
    a.composing === b.composing &&
    a.rect[0] === b.rect[0] &&
    a.rect[1] === b.rect[1] &&
    a.rect[2] === b.rect[2] &&
    a.rect[3] === b.rect[3]
  );
}

export class PageRelay {
  readonly #post: Post;
  /** The text target last sent. */
  #text: TextTarget | null = null;
  /** og.PointerLock.wanted and og.input's raw mouse as last sent. */
  #lockWanted = false;
  #lockRaw = true;
  /** The canvas's CSS cursor as the last frame answer set it, and its `url()` image. */
  #cursor = "default";
  #cursorImage: CursorImage | null = null;
  /** The page asks last sent (fullscreen, lowPower); null before first send. */
  #fullscreen: boolean | null = null;
  #lowPower: boolean | null = null;
  /** Whether footage held the clock, as last sent. */
  #buffering = false;

  constructor(post: Post) {
    this.#post = post;
  }

  relay(answered: ReturnType<Engine["frame"]>): void {
    if (!answered.ok) return;
    const post = this.#post;
    const target = answered.text ?? null;
    if (!sameTextTarget(target, this.#text)) {
      this.#text = target;
      post({ type: "text", target });
    }
    if (answered.copy !== undefined) post({ type: "copy", text: answered.copy });
    if (answered.a11y !== undefined) post({ type: "a11y", update: answered.a11y });
    if (answered.haptics?.length) post({ type: "haptics", patterns: answered.haptics });
    if (answered.rumble?.length) post({ type: "rumble", rumble: answered.rumble });
    const shape = typeof answered.cursor === "string" ? answered.cursor : "default";
    const image = answered.cursorImage !== undefined && answered.cursorImage !== this.#cursorImage;
    if (shape !== this.#cursor || image) {
      this.#cursor = shape;
      if (image) this.#cursorImage = answered.cursorImage ?? null;
      post({ type: "cursor", cursor: this.#cursor, image: this.#cursorImage });
    }
    const wanted = answered.pointerLock === true;
    const raw = answered.rawMouse !== false;
    if (wanted !== this.#lockWanted || raw !== this.#lockRaw) {
      this.#lockWanted = wanted;
      this.#lockRaw = raw;
      post({ type: "pointer-lock", wanted, raw });
    }
    // The player's graphics settings that are the page's to carry out: fullscreen, and the power preference for the next load.
    const fullscreen = answered.fullscreen === true;
    const lowPower = answered.lowPower === true;
    if (fullscreen !== this.#fullscreen || lowPower !== this.#lowPower) {
      this.#fullscreen = fullscreen;
      this.#lowPower = lowPower;
      post({ type: "page", fullscreen, lowPower });
    }
    const buffering = answered.buffering === true;
    if (buffering !== this.#buffering) {
      this.#buffering = buffering;
      post({ type: "buffering", on: buffering });
    }
  }
}

// The engine owns lanes 1–6 and 16 onward. A wait yields the Worker, so
// record it as an async interval, never CPU work or GPU timestamp time.
class WorkerTrace extends Trace {
  #next = 0;

  constructor() {
    super({ producer: "og web trace", process: "og web" });
    this.events.push({ name: "thread_name", ph: "M", pid: 1, tid: 7, args: { name: "web worker" } });
  }

  now(): number {
    return Math.round((unixMs() - this.origin) * 1000);
  }

  frame(name: string, start: number, answer: ReturnType<Engine["frame"]>, scheduled?: number): void {
    const { tick, ticks, rendered, serial } = answer;
    // The engine retains the last sample across skipped ticks and renders.
    const stepMs = ticks ? answer.stepMs : undefined;
    const renderMs = rendered ? answer.renderMs : undefined;
    const delayMs = scheduled === undefined ? undefined : (this.origin - performance.timeOrigin) + start / 1000 - scheduled;
    this.events.push({ name, cat: "worker", ph: "X", pid: 1, tid: 7, ts: start, dur: this.now() - start,
      args: { tick, ticks, stepMs, renderMs, rendered, serial, delayMs } });
  }

  wait(work: string, pending: number): () => void {
    const event = { name: `wait: ${work}`, cat: "worker", pid: 1, tid: 7, id: ++this.#next };
    this.events.push({ ...event, ph: "b", ts: this.now(), args: { pending } });
    return () => this.events.push({ ...event, ph: "e", ts: this.now() });
  }
}

/** The run's trace while one is recorded (src/trace.ts): taken after every frame, so the engine holds a frame's spans at most. */
export class EngineTrace {
  #trace: WorkerTrace | null = null;

  get active(): WorkerTrace | null {
    return this.#trace;
  }

  /** Starts a trace of `engine` (keeping one already recorded) or ends it; false when the module cannot trace. */
  turn(engine: Engine | null, on: boolean): boolean {
    const abi = boundHost()?.abi;
    if (!engine || !abi) return false;
    if (on && !this.#trace) this.#trace = new WorkerTrace();
    if (!on) this.#trace = null;
    abi.og_engine_trace(engine.id, on);
    return true;
  }

  /** What `engine` recorded since the last take joins the trace (`last`: the engine closes its open spans). */
  take(engine: Engine | null, last = false): void {
    const abi = boundHost()?.abi;
    if (!this.#trace || !engine || !abi) return;
    const bytes = abi.og_engine_trace_take(engine.id, last);
    const hostNow = unixMs();
    this.#trace.append(decodeWire(bytes), hostNow);
  }

  /** The document so far with `extra` beside its events; null when none is recorded. */
  document(engine: Engine | null, extra: Record<string, unknown>, compiles: WebPipelineCompile[]): TraceDocument | null {
    if (!this.#trace) return null;
    this.take(engine, true);
    const doc = this.#trace.document(extra);
    // Pipeline tickets are cumulative and can still be open. Build their
    // intervals on the snapshot only so a later take can close them once.
    const origin = this.#trace.origin - performance.timeOrigin;
    const traceEvents = doc.traceEvents.slice();
    for (const [id, c] of compiles.entries()) {
      if (c.made !== null && c.made < origin) continue;
      const event = { name: c.label, cat: "pipeline", pid: 1, tid: 7, id };
      const args = { queuedBeforeTrace: c.asked < origin, queueMs: c.dispatched === null ? null : c.dispatched - c.asked };
      traceEvents.push({ ...event, ph: "b", ts: Math.round(Math.max(0, c.asked - origin) * 1000), args });
      if (c.made !== null) traceEvents.push({ ...event, ph: "e", ts: Math.round((c.made - origin) * 1000), args: { how: c.how } });
    }
    return { ...doc, traceEvents };
  }
}

const captures = new Set(["capture", "marks", "sweep", "capture_views", "capture_strip"]);

/** On the web a null capture may still be waiting for a GPU readback. */
function isPendingCapture(frame: string, answer: string): boolean {
  // Every null result is written `"result":null` (the probe's compact JSON);
  // a frame's answer is megabytes of base64 not worth parsing to learn it is not null.
  if (!answer.includes('"result":null')) return false;
  try {
    const request = JSON.parse(frame) as { method?: string };
    if (!request.method || !captures.has(request.method)) return false;
    const response = JSON.parse(answer) as { result?: unknown; error?: unknown };
    return response.error === undefined && response.result === null;
  } catch {
    return false;
  }
}

/**
 * How long a pending `capture` is asked again, once a display frame, before it is given up on (ms).
 * Wall-clock, not frames: at 60 frames a playing page gave up after 1 s, while a GPU process with
 * a cold shader cache (Edge on D3D12) was still compiling the pipelines queued before the readback.
 */
const CAPTURE_MS = 20_000;

/** Allow another 250 ms per image for a series. */
function waitOf(frame: string): number {
  try {
    const request = JSON.parse(frame) as { method?: string; params?: { values?: unknown[]; views?: unknown[]; count?: number } };
    if (request.method === "sweep") return 250 * (request.params?.values?.length ?? 0) + CAPTURE_MS;
    if (request.method === "capture_views") return 250 * (request.params?.views?.length ?? 0) + CAPTURE_MS;
    if (request.method === "capture_strip") return 250 * Math.min(64, request.params?.count ?? 0) + CAPTURE_MS;
  } catch {
    /* not a sweep */
  }
  return CAPTURE_MS;
}

/** What the probe requests need of the run. */
export interface ProbeRun {
  /** The engine once it started. */
  engine(): Engine | null;
  /** A request under the run's display or scripted capture policy. */
  call(frame: string): string;
  /** Whether a renderer is attached (a capture's readback then lands on a later frame). */
  rendering(): boolean;
  /** Whether a capture asked now meets no pipeline still to make; draws the frame that asks for them. */
  captureReady(): boolean;
  /** The labels of the pipelines asked for and not made yet. */
  unmade(): string[];
  /** The engine failed serving a request. */
  crash(message: string): void;
  /** A display frame is wanted: a capture waits for its readback. */
  schedule(): void;
}

/**
 * The probe's JSON-RPC requests: each answered at once through the ring it
 * came by or a message, or kept and asked again on the following frames
 * while it is a capture whose readback has not landed.
 */
export class ProbeRequests {
  /** The request and answer rings, on a cross-origin isolated page. */
  rings: RpcRings | undefined;
  readonly #run: ProbeRun;
  readonly #post: Post;
  /** Captures waiting for their readback without changing the requested tick. */
  readonly #retries: Array<{ frame: string; started: number; viaRing: boolean; tick: number | null; timeout: number; device: ReturnType<typeof currentDevice> }> = [];

  /** Captures waiting for the pipelines they draw with; `since` is when one was last made. */
  readonly #held: Array<{ frame: string; viaRing: boolean; tick: number; device: ReturnType<typeof currentDevice>; completed: number | undefined; since: number }> = [];

  constructor(run: ProbeRun, post: Post) {
    this.#run = run;
    this.#post = post;
  }

  /** Requests kept for a later frame. */
  get waiting(): number {
    return this.#retries.length + this.#held.length;
  }

  #answer(frame: string, viaRing: boolean): void {
    if (!viaRing || !this.rings || !writeFrame(this.rings.answers, frame)) this.#post({ type: "rpc", frame });
  }

  /** A JSON-RPC error answer to a request frame (its id, or null when it has none). */
  refuse(frame: string, message: string, viaRing: boolean): void {
    const id = (() => {
      try {
        return (JSON.parse(frame) as { id?: unknown }).id ?? null;
      } catch {
        return null;
      }
    })();
    this.#answer(JSON.stringify({ jsonrpc: "2.0", id, error: { code: -32603, message } }), viaRing);
  }

  /** One request frame: answered now, or kept for a retry when it is a capture whose readback has not landed. */
  serve(frame: string, viaRing: boolean, prepared = false): void {
    const engine = this.#run.engine();
    if (!engine) return this.refuse(frame, "the engine has not started", viaRing);
    const device = currentDevice();
    let method: string | undefined;
    try { method = JSON.parse(frame)?.method; } catch { /* The RPC handler reports malformed requests. */ }
    const capturing = method !== undefined && captures.has(method);
    if (capturing && device?.renderError) return this.refuse(frame, device.renderError.message, viaRing);
    let out: string;
    try {
      if (capturing && !prepared && this.#run.rendering() && !this.#run.captureReady()) {
        this.#held.push({ frame, viaRing, tick: engine.world.tick, device, completed: device?.completed, since: performance.now() });
        this.#run.schedule();
        return;
      }
      // A probe call that renders (capture, sweep) waits for the pipelines it meets (og-render gpu/deferred.rs).
      out = this.#run.call(frame);
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      this.refuse(frame, message, viaRing);
      this.#run.crash(message);
      return;
    }
    if (this.#run.rendering() && isPendingCapture(frame, out)) {
      const method = (JSON.parse(frame) as { method: string }).method;
      // Synchronous pipeline creation returns before Dawn processes it. A
      // fence after the copy sees that work even when no async jobs remain.
      const queue = device?.device.queue;
      const wait = waitOf(frame);
      const retry = {
        frame, viaRing, device, tick: method === "sweep" ? null : engine.world.tick,
        started: performance.now(), timeout: queue ? GPU_STALL_MS : wait,
      };
      // The mapping callback can arrive in a later task than the fence.
      // Give it its own budget, without moving the overall GPU deadline.
      const deadline = retry.started + GPU_STALL_MS;
      const done = () => {
        retry.started = performance.now();
        retry.timeout = Math.max(0, Math.min(wait, deadline - retry.started));
      };
      queue?.onSubmittedWorkDone().then(done, done);
      this.#retries.push(retry);
      this.#run.schedule();
    } else this.#answer(out, viaRing);
  }

  /** The kept requests asked again: each answered once its readback landed or its wait ran out. */
  retry(): void {
    const engine = this.#run.engine();
    if (!engine) return;
    this.#prepare(engine);
    for (let i = this.#retries.length - 1; i >= 0; i--) {
      const r = this.#retries[i]!;
      if (r.device !== currentDevice() || r.device?.renderError) {
        this.#retries.splice(i, 1);
        this.refuse(r.frame, r.device?.renderError?.message ?? "WebGPU device lost or replaced during capture", r.viaRing);
        continue;
      }
      if (r.tick !== null && engine.world.tick !== r.tick) {
        this.#retries.splice(i, 1);
        this.refuse(r.frame, `capture requested at tick ${r.tick}, but the world advanced to tick ${engine.world.tick} before its readback completed`, r.viaRing);
        continue;
      }
      const out = this.#run.call(r.frame);
      // A strip advances to its next tile inside the call. Reject unrelated
      // advances between retries, including a second client's play command.
      if (r.tick !== null && engine.world.tick !== r.tick && JSON.parse(r.frame).method === "capture_strip") r.tick = engine.world.tick;
      if (!isPendingCapture(r.frame, out)) {
        this.#retries.splice(i, 1);
        this.#answer(out, r.viaRing);
      } else if (performance.now() - r.started >= r.timeout) {
        this.#retries.splice(i, 1);
        this.refuse(r.frame, `capture readback did not complete within ${r.timeout} ms (presentation work or GPU mapping is still pending)`, r.viaRing);
      }
    }
  }

  /** The held captures: served in order once their pipelines are made, given up on when none was for GPU_STALL_MS. */
  #prepare(engine: Engine): void {
    const now = performance.now();
    for (const h of this.#held.splice(0)) {
      const device = currentDevice();
      if (h.device !== device || device?.renderError) this.refuse(h.frame, device?.renderError?.message ?? "WebGPU device lost or replaced during capture", h.viaRing);
      else if (engine.world.tick !== h.tick) this.refuse(h.frame, `capture requested at tick ${h.tick}, but the world advanced to tick ${engine.world.tick} before its pipelines were made`, h.viaRing);
      else if (this.#run.captureReady()) this.serve(h.frame, h.viaRing, true);
      else {
        if (device?.completed !== h.completed) Object.assign(h, { completed: device?.completed, since: now });
        if (now - h.since >= GPU_STALL_MS) this.refuse(h.frame, `capture waited ${GPU_STALL_MS} ms without a pipeline being made; still to make${named(this.#run.unmade()) || ": none, the frame still leaves draws out"}`, h.viaRing);
        else this.#held.push(h);
      }
    }
  }

  /** Every request waiting on the ring, served. */
  drain(): void {
    if (this.#run.engine() && this.rings) for (const frame of readFrames(this.rings.requests)) this.serve(frame, true);
  }
}
