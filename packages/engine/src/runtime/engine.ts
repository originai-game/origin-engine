import type * as Api from "@origingame/engine";
import type * as Internal from "../../types/internal.d.ts";
import { type Custom, EngineProbe, RuntimeProbe } from "../generated/calls.ts";
import { DISPATCH_COMMAND, DISPATCH_CONDITION, DISPATCH_FACTS, DISPATCH_HOOK, DISPATCH_PLATFORM, DISPATCH_SYSTEM, DISPATCH_UI, DISPATCH_UI_CHECKPOINT_CAPTURE, type Dispatcher } from "../generated/abi.ts";
import type { EngineOpening } from "../../types/index.d.ts";
import type { A11yUpdate } from "../web/a11y.ts";
import { type PlatformAnswer, type PlatformCall, type PlatformHost, type PlatformLink, type PlatformNotice, noPlatform } from "../platform-local.ts";
import { type ServerAnswer, type ServerCall, type ServerHost, type ServerLink, type ServerNoticePayload, noServer } from "../server-host.ts";
import { type GameToken, callbacks, conditions, engineGames, engineRoots, gameHandles, hookEntries, systems } from "./declare.ts";
import { abi, registeringUi } from "./host.ts";
import { PENDING_PLATFORM, PENDING_SERVER, pendingBits, readSystemTimeScale } from "./frame-header.ts";
import { hasPendingUiEvents, isFrameHeaderActive } from "./ui-sync.ts";
import { checkedProbe } from "./probe-params.ts";
import { dirtyRecords, flushRecords, forgetRecords } from "./resources.ts";
import { type CursorImage, type Result, refused } from "./result.ts";
import { rt } from "./state.ts";
import { QueryImpl, learnBuild } from "./views.ts";
import { rateOf, rates, uiReactor, uiReactors, worldFor, worlds } from "./world.ts";
import { decodeWire, encodeWire } from "./wire.ts";
import { disposeRenderer, readUiState, renderers, runPresentationMounts } from "../ui/index.ts";
import { disposeLoading, pumpLoading } from "../ui/loading.ts";
import { disposeInspector, pumpInspector } from "../ui/inspector-host.ts";

// ── the dispatcher ────────────────────────────────────────────────────────

/** A thrown value as text: an Error's `Name: message`, then its stack (V8's stack starts with that line; JavaScriptCore's, Safari's, is the frames alone). */
export function message(e: unknown): string {
  const text = e instanceof Error ? (e.stack?.startsWith(String(e)) ? e.stack : [String(e), e.stack].filter(Boolean).join("\n")) : String(e);
  if (text.length === 0) return "game code threw an empty error";
  return text;
}

const engines = new Map<number, Engine>();

/** Dispatch kinds: system, command, facts, condition, hook, platform, UI registration. */
export const dispatch: Dispatcher = (kind, engine, id, query, tick, dt, elapsed, payload) => {
  try {
    const decoded = kind === DISPATCH_SYSTEM && payload.length === 0 ? null : decodeWire(payload);
    return encodeWire(dispatchCall(kind, engine, id, query, tick, dt, elapsed, decoded));
  } catch (e) {
    return encodeWire(refused(message(e)));
  }
};

function dispatchCall(kind: number, engine: number, id: number, query: number, tick: number, dt: number, elapsed: number, payload: unknown): Result<unknown> {
  if (kind === DISPATCH_UI_CHECKPOINT_CAPTURE) {
    try {
      // The stores take a checkpoint the host restored (a restore that
      // applied between ticks), then hand over theirs if they changed.
      uiReactor(worldFor(engine)).syncCheckpoint();
      return { ok: true, value: null };
    } catch (e) {
      return refused(message(e));
    }
  }
  if (kind === DISPATCH_PLATFORM) {
    const outerCall = rt.calling;
    rt.calling = { engine, tick, world: worldFor(engine) };
    try {
      const eng = engines.get(engine);
      eng?.pumpPlatform();
      eng?.pumpServer();
      pumpInspector(engine);
      pumpLoading(engine);
      // Stores the host wrote outside a TS call (the probe server's
      // restore, a rollback) reach their subscribers before the UI's ops.
      uiReactors.get(engine)?.flush();
      // The TSX UI's ops since the last boundary, and its events back.
      const ui = renderers.get(engine);
      if (ui) {
        // An event waiting for its handler finds the UI drawn.
        ui.boundary({ tick, dt }, payload === true && !hasPendingUiEvents());
        readUiState(ui, engine);
        ui.flush();
        uiReactors.get(engine)?.flush();
        const errors = ui.errors.splice(0);
        if (errors.length > 0) return refused(errors.join("\n"));
      }
      return { ok: true, value: null };
    } catch (e) {
      return refused(message(e));
    } finally {
      rt.calling = outerCall;
    }
  }
  const fn = callbacks[id];
  const world = worldFor(engine);
  const outer = rt.running;
  const outerCall = rt.calling;
  rt.calling = { engine, tick, world };
  rt.engineCalls++;
  rt.inGame++;
  // What the shared buffer held for an outer call is gone.
  const described = ++rt.sharedStamp;
  try {
    // start runs inside og_engine_create, before Engine's constructor.
    // Assertions in that first callback must know whether this is publish.
    learnBuild(engine);
    if (kind === DISPATCH_UI) {
      const errors: string[] = [];
      return registeringUi(errors, () => {
        const result = uiReactor(world).registerPresentation(() => {
          runPresentationMounts(engine, () => fn?.(world));
        });
        if (!result.ok) errors.push(result.reason);
        return errors.length > 0 ? refused(errors.join("\n")) : { ok: true, value: null };
      });
    }
    if (kind === DISPATCH_SYSTEM) {
      const system = systems.get(id);
      if (!system || !fn) return refused(`the dispatcher has no system with callback id ${id}: the bundle declared ${systems.size} system(s); was the engine built from another bundle?`);
      rt.running = { system, tick };
      const scale = payload !== null ? (payload as Internal.SystemTimeScale) : readSystemTimeScale();
      const time = Object.freeze({
        tick, dt, elapsed, rate: rateOf(engine),
        scale: scale.scale,
        hitStopTicks: scale.hitStopTicks,
        scaledDt: scale.scaledDt,
        scaledElapsed: scale.scaledElapsed,
      });
      fn(new QueryImpl(query, system, engine, described), time, world);
      flushRecords();
      return { ok: true, value: null };
    }
    if (!fn) return refused(`the dispatcher has no callback with id ${id}`);
    if (kind === DISPATCH_CONDITION || kind === DISPATCH_HOOK) {
      const entry = (kind === DISPATCH_CONDITION ? conditions : hookEntries).get(id);
      if (!entry) return refused(`the dispatcher has no ${kind === DISPATCH_CONDITION ? "run condition" : "hook"} with callback id ${id}`);
      rt.running = { system: entry, tick };
      if (kind === DISPATCH_CONDITION) {
        const holds = fn(world) === true;
        flushRecords();
        return { ok: true, value: holds };
      }
      fn(world, Number(payload));
      flushRecords();
      return { ok: true, value: null };
    }
    if (kind === DISPATCH_COMMAND) {
      if (!Array.isArray(payload) || !payload.every((v) => typeof v === "string")) return refused("command arguments must be a list of strings");
      fn(world, Object.freeze(payload));
      flushRecords();
      return { ok: true, value: null };
    }
    if (kind === DISPATCH_FACTS) {
      const facts = fn(world, ...(Array.isArray(payload) ? payload : [])) ?? null;
      flushRecords();
      return { ok: true, value: facts };
    }
    return refused(`unknown dispatch kind ${kind}`);
  } catch (e) {
    return refused(message(e));
  } finally {
    // What game code wrote before it threw is written too, as a write
    // straight through would have been.
    if (dirtyRecords.length > 0) {
      try {
        flushRecords();
      } catch {
        // The throw already failed the call; this refusal adds nothing.
      }
    }
    // The TSX UI's ops this call wrote (a store a system set, through
    // useStore) reach the tree now, not at the next boundary: og.ui.end
    // lays the tree out inside the tick, so a store set in tick t is drawn
    // in tick t's frame.
    const ui = renderers.get(engine);
    if (ui?.pending) {
      try {
        ui.flush();
      } catch (e) {
        ui.errors.push(message(e));
      }
    }
    try {
      const reactor = uiReactors.get(engine);
      if (reactor?.isDirty) reactor.flush();
    } finally {
      rt.inGame--;
      rt.running = outer;
      rt.calling = outerCall;
      rt.epoch++;
      rt.engineCalls++;
      // A system's archetypes in the shared buffer are retired with its views.
      rt.sharedStamp++;
    }
  }
}

// ── engines ───────────────────────────────────────────────────────────────

export interface CreateOptions {
  /** Overrides GameDesc.seed (a replay seed). */
  readonly seed?: number;
  /** The project directory (native) or URL base (web) whose `cooked/` bundle the engine opens before the first tick. */
  readonly root?: string;
  /** The content base og.load.data reads catalogs from: a directory (`og run --content`) or an https URL (the page's `content`). */
  readonly content?: string;
  /** The host names the content base after the engine starts (og_engine_set_content: a page waiting for its Player's hello); og.load.data loads wait for it. */
  readonly contentLater?: boolean;
  /** The host names what carries the rooms after the engine starts (setRoomHost: a page waiting for its Player's hello); a room the game asks for before then waits for it. */
  readonly roomsLater?: boolean;
  /**
   * Normalized startup data from the checked project (`og run`, `og test`,
   * `og dev` and `og build` pass it): `tick`, `seed`, `scenes` and `scene` fill the
   * GameDesc fields the game leaves unset, and one set in both places to
   * different values refuses the engine.
   */
  readonly project?: Api.ProjectStartup;
  /** Run GameDesc.start at the first tick boundary instead of now, so a host can attach its renderer and report the viewport first (the web Worker does). */
  readonly deferStart?: boolean;
  /** The locale the host asks og.i18n for: the browser's language, `og run --locale`. */
  readonly locale?: string;
  /** The host mirrors the UI's accessibility tree (the web Worker): a frame's answer carries `a11y` when the tree changed. */
  readonly a11y?: boolean;
}

/** A file the command channel produced (`og_engine_take_outputs`). */
export interface CommandOutput {
  readonly tick: number;
  readonly action: string;
  /** Where to write it: the script's path, or `<action>-<tick>.<ext>`. */
  readonly file: string;
  readonly kind: "png" | "json" | "text" | "wav";
  /** Base64 for a PNG, the text otherwise. */
  readonly data: string;
}

/** One log line (`og_engine_take_log`). */
export interface LogLine {
  readonly tick: number;
  readonly warning: boolean;
  readonly text: string;
}

/** Start a new bundle's declarations before importing it again (hot reload). */
export function beginBundle(): void {
  abi().og_host_begin_bundle();
}

/**
 * The host's wall clock as og.platform hands it to the game (og.platform.now,
 * PlatformResult.time): read only between ticks, when the platform attaches
 * and when an answer arrives, so it reaches the world as host input.
 */
export interface HostClock {
  /** PlatformInfo.clock: `system`, `browser`, `fixed` or `player`. */
  readonly kind: string;
  /** UTC milliseconds since 1970. */
  now(): number;
}

/** The machine's clock: the native host's (`system`), the web host's (`browser`). */
export const systemClock = (kind = "system"): HostClock => ({ kind, now: () => Date.now() });

/** A clock that starts at `startMs` on tick 0 and moves with the engine's ticks (`og run --clock`, playtests): reproducible. */
export function fixedClock(engine: Engine, startMs: number): HostClock {
  return { kind: "fixed", now: () => startMs + (engine.world.tick * 1000) / rateOf(engine.id) };
}

/** A frame's answer (`Engine.frame`, `Engine.present`). */
export interface FrameAnswer {
  ok: boolean;
  ticks?: number;
  tick?: number;
  rendered?: boolean;
  /** The loading screen covers the game (og.loading). */
  loading?: boolean;
  paused?: boolean;
  quit?: boolean;
  behind?: number;
  /** Wall milliseconds a tick took (this frame's mean, or the last frame's that ticked) and the last render took. */
  stepMs?: number;
  renderMs?: number;
  /** The last render was a profiler's serial frame (one in thirty while perf records): its renderMs is not a real frame's. */
  serial?: boolean;
  /** The command channel's steps still to run (scheduled, or a screenshot waiting for its frame): a script has ended at 0, however a restore moved og.Time. */
  pending?: number;
  reason?: string;
  /** The UI's focused text control (web/text-input.ts's TextTarget), or null. */
  text?: { path: string; rect: [number, number, number, number]; multiline: boolean; selection: string; composing: boolean } | null;
  /** Text a copy or cut took this frame. */
  copy?: string;
  /** The haptic patterns the UI's feedback played since the last frame, at the player's strength: [startMs, ms, low, high] pulses (web/haptics.ts plays them). */
  haptics?: [number, number, number, number][][];
  /** og.input.rumble's requests since the last frame: [pad (-1 every pad), low, high, ms] (web/gamepad.ts playRumble plays them). */
  rumble?: [number, number, number, number][];
  /** What changed in the UI's accessibility tree since the last frame, when the engine was created with `a11y` (web/a11y.ts mirrors it). */
  a11y?: A11yUpdate;
  /** The clock is paused until a video frame or newly revealed scene can be shown (web/shell.ts onBuffering). Absent: false. */
  buffering?: boolean;
  /** og.PointerLock.wanted: the game asks for the pointer lock (the web shell requests it on the next press on the canvas, and exits it when false). */
  pointerLock?: boolean;
  /** The pointer's shape the UI resolved over what it is on (a CSS cursor name: og.ui.frameCursor). */
  cursor?: string;
  /** On the frames where it changed: the first of the cursor's CSS `url()` images that loads, row-major RGBA8 in base64 with its hotspot, or null for none (`cursor` is its fallback). */
  cursorImage?: CursorImage | null;
  /** The player's graphics settings ask for fullscreen (og.render.setDisplay's `fullscreen`): the host enters or leaves it and reports it (`presentFullscreen`). */
  fullscreen?: boolean;
  /** The power preference the next load's GPU adapter is asked for: low power (the web shell keeps it in the page's storage). */
  lowPower?: boolean;
  /** Ask pointer lock for raw mouse movement (og.input.setMouse's `raw`: unadjustedMovement). */
  rawMouse?: boolean;
}

/** A running engine: one world, its probe, and the host's lifecycle calls. */
export class Engine {
  readonly id: number;
  readonly game: GameToken;
  /** The engine's world, as game code sees it. */
  readonly world: Api.World;
  /** The engine's probe: the current RuntimeProbe contract and the wire members. */
  readonly probe: Api.EngineProbe;

  #platform: PlatformHost = noPlatform;
  #server: ServerHost = noServer;
  #clock: HostClock = systemClock();

  constructor(id: number, game: GameToken) {
    this.id = id;
    this.game = game;
    this.world = worldFor(id) as unknown as Api.World;
    this.probe = makeProbe(id) as unknown as Api.EngineProbe;
    learnBuild(id);
    this.attachPlatform(noPlatform);
    this.attachServer(noServer);
    engines.set(id, this);
  }

  /** The fixed tick rate the engine runs at, in hertz (GameDesc.tick, else project.ts's `tick`, else 60). */
  get rate(): number {
    return rateOf(this.id);
  }

  /** Ordered room operations for the provider, with raw binary payloads. */
  takeRoom(): Internal.RoomHostOp[] {
    return decodeWire(abi().og_room_take(this.id));
  }

  /** Deliver provider input; malformed input is a refused Result. */
  deliverRoom(event: Internal.RoomHostEvent): Result<void> {
    return decodeWire(abi().og_room_deliver(this.id, encodeWire(event)));
  }

  /** Name the room provider and, optionally, join a Play-link room once. */
  setRoomHost(host: string, join = ""): Result<void> {
    return decodeWire(abi().og_room_set_host(this.id, encodeWire({ host, join })));
  }

  /** Ordered shared-world connection operations, with raw protocol bytes. */
  takeShared(): Internal.SharedHostOp[] {
    return decodeWire(abi().og_shared_take(this.id));
  }

  /** Deliver shared-world input, journaled without credentials and applied next tick. */
  deliverShared(event: Internal.SharedHostEvent): Result<void> {
    return decodeWire(abi().og_shared_deliver(this.id, encodeWire(event)));
  }

  /** Attach what answers og.platform's calls: the native host's local store, the web shell's Player bridge. */
  attachPlatform(host: PlatformHost): void {
    this.#platform = host;
    abi().og_platform_set_host(this.id, encodeWire({ host: host.host, capabilities: host.capabilities, time: host.time ?? this.#clock.now(), clock: host.time === undefined ? this.#clock.kind : "player" }));
  }

  /** Attach what answers og.server's calls (standalone HTTP/WebSocket server or web shell bridge). */
  attachServer(host: ServerHost): void {
    if (this.#server !== host) this.#server.close?.();
    this.#server = host;
    abi().og_server_set_host(this.id, encodeWire({
      host: host.host,
      connected: host.connected,
      player: host.player ?? "",
      name: host.name ?? "",
    }));
    host.attach?.(this.#serverLink);
  }

  /** Set the clock og.platform tells the game (before attachPlatform, which tells it the time). */
  setClock(clock: HostClock): void {
    this.#clock = clock;
    abi().og_platform_set_host(this.id, encodeWire({ host: this.#platform.host, capabilities: this.#platform.capabilities, time: clock.now(), clock: clock.kind }));
  }

  /** Hand the platform calls made since the last pump to the attached host (before and after every advance and frame, after a command). */
  pumpPlatform(): void {
    const host = this.#platform;
    if (isFrameHeaderActive() && !host.poll && (pendingBits() & PENDING_PLATFORM) === 0) return;
    const calls = decodeWire<PlatformCall[]>(abi().og_platform_take(this.id));
    if (calls.length === 0 && !host.poll) return;
    const link = this.#link;
    if (calls.length > 0) host.handle(calls, link.answer, link);
    host.poll?.(link);
  }

  /** Hand queued og.server calls to the attached game server host. */
  pumpServer(): void {
    const host = this.#server;
    if (isFrameHeaderActive() && !host.poll && (pendingBits() & PENDING_SERVER) === 0) return;
    const calls = decodeWire<ServerCall[]>(abi().og_server_take(this.id));
    if (calls.length === 0 && !host.poll) return;
    const link = this.#serverLink;
    if (calls.length > 0) host.handle(calls, link.answer, link);
    host.poll?.(link);
  }

  /** What the attached host may do besides answering: notices, and pausing the game while an ad shows. */
  readonly #link: PlatformLink = (() => {
    const engine = this;
    return {
      get tick() {
        return engine.world.tick;
      },
      answer: (request: number, answer: PlatformAnswer) => void engine.answerPlatform(request, answer),
      chunk: (request: number, seq: number, data: unknown, done?: boolean) => void engine.chunkPlatform(request, seq, data, done),
      notify: (notice: PlatformNotice) => void engine.notifyPlatform(notice),
      pause: () => void engine.probe.pause(),
      resume: () => void engine.probe.resume(),
    };
  })();

  readonly #serverLink: ServerLink = (() => {
    const engine = this;
    return {
      get tick() {
        return engine.world.tick;
      },
      answer: (request: number, answer: ServerAnswer) => void engine.answerServer(request, answer),
      notify: (notice: ServerNoticePayload) => void engine.notifyServer(notice),
      setHost: (info) => void abi().og_server_set_host(engine.id, encodeWire(info)),
    };
  })();

  /** Unasked host input (a purchase settled, entitlements changed, an invite): applied at the start of the next tick as og.PlatformNotice. */
  notifyPlatform(notice: PlatformNotice): boolean {
    const timed = typeof notice.time === "number" ? { ...notice, clock: "player" } : { ...notice, time: this.#clock.now() };
    return abi().og_platform_notify(this.id, encodeWire(timed));
  }

  /** Deliver a server-pushed notice; applied at the start of the next tick as og.ServerNotice. */
  notifyServer(notice: ServerNoticePayload): boolean {
    const timed = typeof notice.time === "number" ? notice : { ...notice, time: this.#clock.now() };
    return abi().og_server_notify(this.id, encodeWire(timed));
  }

  /** og.platform's calls the world has no answer to yet: in flight at the host, or answered and applied at the next tick's start. */
  platformPending(): number {
    return (decodeWire<{ pending?: number }>(abi().og_platform_info(this.id)).pending ?? 0) as number;
  }

  /** og.server's calls still awaiting answers or tick-boundary application. */
  serverPending(): number {
    return (decodeWire<{ pending?: number }>(abi().og_server_info(this.id)).pending ?? 0) as number;
  }

  /** Answer one platform call; applied at the start of the next tick. */
  answerPlatform(request: number, answer: PlatformAnswer): boolean {
    // An answer that carries no time (a Player before the time ask, the local platform) gets the host clock's.
    const timed = typeof answer.time === "number" ? { ...answer, clock: "player" } : { ...answer, time: this.#clock.now() };
    return abi().og_platform_answer(this.id, request, encodeWire(timed));
  }

  /** Deliver one streaming chunk for an open platform call; applied at the start of the next tick. */
  chunkPlatform(request: number, seq: number, data: unknown, done = false): boolean {
    return abi().og_platform_chunk(this.id, request, encodeWire({ seq, data, done }));
  }

  /** Answer one server call; applied at the start of the next tick. */
  answerServer(request: number, answer: ServerAnswer): boolean {
    const timed = typeof answer.time === "number" ? answer : { ...answer, time: this.#clock.now() };
    return abi().og_server_answer(this.id, request, encodeWire(timed));
  }

  /** Take fixed steps: the tick reached, or the first failing system with its tick. */
  advance(steps: number): Result<number> {
    const answer = decodeWire<Result<number>>(abi().og_engine_advance(this.id, steps));
    rt.epoch++;
    return answer;
  }

  /** Finish startup content and GameDesc.start without advancing the fixed tick.
   * A host using deferStart calls this after attaching its renderer and textures.
   */
  async prepare(): Promise<Result<void>> {
    for (;;) {
      const answer = decodeWire<Result<number> & { ready: boolean }>(abi().og_engine_advance(this.id, 0));
      rt.epoch++;
      if (!answer.ok) return answer;
      if (answer.ready) return { ok: true, value: undefined };
      await new Promise((done) => setTimeout(done, 0));
    }
  }

  /** Run a registered command action now, between ticks. */
  command(action: string, args: readonly string[] = []): Result<void> {
    const answer = decodeWire<Result<void>>(abi().og_engine_command(this.id, action, encodeWire(args)));
    rt.epoch++;
    this.pumpPlatform();
    this.pumpServer();
    return answer;
  }

  /** A harness's frame: tick by `elapsedMs` of its own clock (through the probe: due command steps run), then render. */
  frame(elapsedMs: number): FrameAnswer {
    this.pumpPlatform();
    this.pumpServer();
    const answer = decodeWire<FrameAnswer>(abi().og_engine_frame(this.id, elapsedMs));
    rt.epoch++;
    this.pumpPlatform();
    this.pumpServer();
    return answer;
  }

  /**
   * One display frame of a presenting host at `nowMs` on its own clock (requestAnimationFrame's timestamp, the
   * desktop window loop's): the engine keeps the frame cap, measures the display and draws this frame or skips it
   * (`drawn`); `nextMs` is when the next frame to draw is due, which a host without a display callback waits until.
   */
  present(nowMs: number): FrameAnswer & { drawn: boolean; nextMs: number } {
    const answer = decodeWire<FrameAnswer & { drawn: boolean; nextMs: number }>(abi().og_present_frame(this.id, nowMs));
    rt.epoch++;
    return answer;
  }

  /** The clock stopped, held or went on (play paused or resumed, a capture's wait): the next `present` draws, handed no time from before, and an opening not whole yet ends. */
  presentResume(): void {
    abi().og_present_resume(this.id);
  }

  /** The display's refresh rate as the host reads it from the display (a desktop window's monitor), Hz; 0 is unknown. */
  presentRefresh(hz: number): void {
    abi().og_present_refresh(this.id, hz);
  }

  /** The host's window went fullscreen or left it: og.render.display's `fullscreen`, which the player's setting follows. */
  presentFullscreen(on: boolean): void {
    abi().og_present_fullscreen(this.id, on);
  }

  /**
   * How far the opening scene is, after a frame drawn with the clock held (`frame(0)`): the host keeps its loading
   * screen up, drawing such frames, until `whole`. Takes the first tick, once it can go on, and no other.
   */
  opening(): Result<EngineOpening> {
    const ask = () => decodeWire<EngineOpening>(abi().og_present_opening(this.id));
    const value = ask();
    if (!value.tick) return { ok: true, value };
    const reached = this.advance(1);
    return reached.ok ? { ok: true, value: ask() } : reached;
  }

  /** The probe's JSON-RPC 2.0 entry: one request frame in, its answer frame out. */
  call(frame: string): string {
    const answer = abi().og_engine_call(this.id, frame);
    rt.epoch++;
    return answer;
  }

  /** Files the command channel produced since the last call. */
  takeOutputs(): CommandOutput[] {
    return decodeWire(abi().og_engine_take_outputs(this.id));
  }

  /** Log lines since the last call. */
  takeLog(): LogLine[] {
    return decodeWire<LogLine[]>(abi().og_engine_take_log(this.id));
  }

  /** The world hash, hex: equal hashes mean equal worlds. */
  hash(): string {
    const dump = decodeWire<{ hash?: string } | null>(abi().og_engine_probe_dump(this.id, encodeWire({ what: "world" })));
    return dump?.hash ?? "";
  }

  destroy(): boolean {
    rt.epoch++;
    this.#server.close?.();
    disposeInspector(this.id);
    disposeLoading(this.id);
    disposeRenderer(this.id);
    for (const scope of uiReactors.get(this.id)?.scopes.values() ?? []) scope.dispose();
    uiReactors.delete(this.id);
    engines.delete(this.id);
    worlds.delete(this.id);
    rates.delete(this.id);
    engineGames.delete(this.id);
    engineRoots.delete(this.id);
    forgetRecords(this.id);
    return abi().og_engine_destroy(this.id);
  }
}

/** Assemble an engine from a declared game (the bundle's default export). */
export function createEngine(game: GameToken, options: CreateOptions = {}): Result<Engine> {
  const handle = gameHandles.get(game);
  if (handle === undefined) return refused("not a game: pass the bundle's default export, the result of og.game()");
  rt.creatingRoot = options.root;
  let answer: Result<number>;
  try {
    answer = decodeWire<Result<number>>(abi().og_engine_create(handle, encodeWire(options)));
  } finally {
    rt.creatingRoot = undefined;
  }
  if (!answer.ok) return answer;
  forgetRecords(answer.value);
  engineGames.set(answer.value, game);
  if (options.root !== undefined) engineRoots.set(answer.value, options.root);
  return { ok: true, value: new Engine(answer.value, game) };
}

function makeProbe(id: number) {
  return checkedProbe(new EngineProbe(id));
}

/** The probe's `custom` members (IDL `probe`): stepping and restoring make every view stale, and a restore remounts the UI. */
export const runtimeProbeCustom: Custom["RuntimeProbe"] = {
  advance(probe, steps) {
    const t = abi().og_runtime_probe_advance(RuntimeProbe.handleOf(probe), steps);
    rt.epoch++;
    return t;
  },
  run(probe, program) {
    const r = decodeWire(abi().og_runtime_probe_run(RuntimeProbe.handleOf(probe), encodeWire(program)));
    rt.epoch++;
    return r;
  },
};

export const engineProbeCustom: Custom["EngineProbe"] = {
  snapshot(probe) {
    const id = EngineProbe.handleOf(probe);
    uiReactors.get(id)?.syncCheckpoint();
    return decodeWire(abi().og_engine_probe_snapshot(id));
  },
  restore(probe, sid) {
    rt.epoch++;
    const id = EngineProbe.handleOf(probe);
    const restored = abi().og_engine_probe_restore(id, sid);
    // The stores' restored values reach their subscribers.
    if (restored) uiReactors.get(id)?.pull();
    return restored;
  },
};
