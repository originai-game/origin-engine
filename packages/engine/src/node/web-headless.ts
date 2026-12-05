// Drives the exact Worker bundle emitted by og build, without a browser or
// GPU by default. Node/Dawn also supplies WebGPU for offscreen captures.
// Only the Worker's message port and file transport are supplied here;
// boot, game registration, wasm binding, input and ticks stay in that bundle.
// Run in a fresh process: the engine binding and Worker scope are process-wide.
import { readFileSync, realpathSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import type { Start, Message } from "../web/worker/messages.ts";
import { noPlatform, type PlatformCall } from "../platform-local.ts";

export interface WebReplay {
  readonly bundle: string;
  readonly start: Omit<Start, "type" | "canvas" | "autoplay" | "prime" | "lanes" | "ring" | "rpc">;
  readonly ticks: number;
  readonly inputs?: readonly { readonly tick: number; readonly event: Extract<Message, { type: "input" }>["event"] }[];
  /** Native probe actions, in order at tick zero, before `inputs` and shots. */
  readonly commands?: readonly { readonly action: string; readonly args?: string[] }[];
  /** Dawn frames taken during the one replay, each at its own tick. */
  readonly capture?: { readonly webgpu: string; readonly warmupFrames: number; readonly shots: readonly WebShot[] };
}

/** One frame after `tick` simulation ticks; `dump_ui` also writes the JSON-RPC UI dump of that tick. */
export interface WebShot {
  readonly tick: number;
  readonly file: string;
  readonly dump_ui?: string;
}

/** Dawn supplies WebGPU itself; neither a canvas nor a DOM is emulated. */
export async function installDawn(module: string) {
  const state = { adapter: undefined as { vendor: string; architecture: string; device: string; description: string } | undefined, errors: [] as string[] };
  const devices = new Set<{ queue: { onSubmittedWorkDone(): Promise<unknown> }; destroy(): void; lost: Promise<unknown> }>();
  const savedNavigator = Object.getOwnPropertyDescriptor(globalThis, "navigator");
  const savedWorker = Object.getOwnPropertyDescriptor(globalThis, "WorkerGlobalScope");
  const { create, globals } = await import(module);
  Object.assign(globalThis, globals);
  const proto = globals.GPUAdapter.prototype;
  const requestDevice = proto.requestDevice;
  proto.requestDevice = async function (...args: unknown[]) {
    const info = this.info;
    state.adapter = { vendor: info?.vendor, architecture: info?.architecture, device: info?.device, description: info?.description };
    if (info?.isFallbackAdapter || this.isFallbackAdapter) throw new Error("Dawn selected a software adapter: GPU frame unchecked");
    const device = await requestDevice.apply(this, args);
    devices.add(device);
    device.addEventListener("uncapturederror", (event: { error: { message: string } }) => state.errors.push(event.error.message));
    return device;
  };
  Object.defineProperty(globalThis, "navigator", { value: { gpu: create(process.platform === "darwin" ? [] : ["backend=vulkan"]) }, configurable: true });
  // wgpu discovers the worker-capable WebGPU host through this nominal global.
  Object.defineProperty(globalThis, "WorkerGlobalScope", { value: Object, configurable: true });
  return Object.assign(state, {
    /** Stop producers and settle pipeline compilation before closing Dawn. */
    async close(): Promise<void> {
      try {
        const closed = await Promise.allSettled([...devices].map(async (device) => {
          try {
            await device.queue.onSubmittedWorkDone();
          } finally {
            device.destroy();
            await device.lost;
          }
        }));
        const failed = closed.find((result) => result.status === "rejected");
        if (failed?.status === "rejected") throw failed.reason;
      } finally {
        devices.clear();
        proto.requestDevice = requestDevice;
        // Dawn's poller lives as long as create()'s GPU object. Release it,
        // rather than forcing Node to exit with compiler threads still live.
        if (savedNavigator) Object.defineProperty(globalThis, "navigator", savedNavigator);
        else Reflect.deleteProperty(globalThis, "navigator");
        if (savedWorker) Object.defineProperty(globalThis, "WorkerGlobalScope", savedWorker);
        else Reflect.deleteProperty(globalThis, "WorkerGlobalScope");
      }
    },
  });
}

/** A scripted replay through the web Worker's public message protocol. */
export async function replayWeb(replay: WebReplay): Promise<{ host: "web"; jsEngine: "JavaScriptCore" | "V8"; hashes: string[]; renderer?: "Dawn"; gpu?: Awaited<ReturnType<typeof installDawn>>["adapter"]; shots: string[] }> {
  if (!Number.isSafeInteger(replay.ticks) || replay.ticks < 0) throw new Error("ticks must be a nonnegative integer");
  for (const input of replay.inputs ?? []) {
    if (!Number.isSafeInteger(input.tick) || input.tick < 0 || input.tick >= replay.ticks) throw new Error("input tick must be inside the replay");
  }
  if (replay.capture && !replay.capture.shots.length) throw new Error("capture needs at least one shot");
  for (const shot of replay.capture?.shots ?? []) {
    if (!Number.isSafeInteger(shot.tick) || shot.tick < 0 || shot.tick > replay.ticks) throw new Error("shot tick must be inside the replay");
  }
  const shots: string[] = [];
  const savedFetch = globalThis.fetch;
  const savedSelf = Object.getOwnPropertyDescriptor(globalThis, "self");
  const savedConsole = { error: console.error, warn: console.warn, log: console.log, info: console.info };
  let dawn: Awaited<ReturnType<typeof installDawn>> | undefined;
  const scope = {
    onmessage: null as ((event: { data: Message }) => unknown) | null,
    postMessage(message: unknown) {
      const m = message as { type: string; id?: number; value?: unknown; error?: unknown; message?: string; reason?: string; lines?: string[]; calls?: PlatformCall[]; frame?: string };
      if (m.type === "error" || m.type === "crash") throw new Error(m.message ?? JSON.stringify(m.error));
      if (m.type === "unsupported") throw new Error(m.reason ?? "WebGPU unavailable: frame unchecked");
      if (m.type === "log" && m.lines?.length) process.stderr.write(`${m.lines.join("\n")}\n`);
      if (m.type === "platform") noPlatform.handle(m.calls!, (request, answer) => {
        void scope.onmessage!({ data: { type: "platform-answer", request, answer } });
      });
      if (m.type === "result") {
        if (m.error) answer?.reject(new Error(String(m.error)));
        else answer?.resolve(m.value);
      }
      if (m.type === "rpc") {
        const rpc = JSON.parse(m.frame!) as { result?: unknown; error?: unknown };
        if (rpc.error) answer?.reject(new Error(JSON.stringify(rpc.error)));
        else answer?.resolve(rpc.result);
      }
      if (m.type === "ready") ready = true;
    },
  };
  let answer: { resolve(value: unknown): void; reject(error: Error): void } | undefined;
  let ready = false;
  // Node's fetch does not read file URLs. Keep every other transport (and
  // integrity checking for network resources) on the host's own fetch.
  globalThis.fetch = async (input, init) => {
    const url = input instanceof Request ? input.url : String(input);
    if (!url.startsWith("file:")) return savedFetch(input, init);
    try {
      return new Response(new Uint8Array(readFileSync(new URL(url))), { headers: { "content-type": url.endsWith(".wasm") ? "application/wasm" : "application/octet-stream" } });
    } catch {
      return new Response(null, { status: 404 });
    }
  };
  // js-sys discovers its global through self before globalThis. Forward
  // host globals (including Dawn's navigator.gpu), not just the message port.
  Object.setPrototypeOf(scope, globalThis);
  Object.defineProperty(globalThis, "self", { value: scope, configurable: true });
  const send = async (data: Message) => { await scope.onmessage!({ data }); };
  try {
    if (replay.start.offscreen && !replay.capture) throw new Error("offscreen runner needs capture options");
    if (replay.capture) dawn = await installDawn(replay.capture.webgpu);
    await import(pathToFileURL(resolve(replay.bundle)).href);
    if (!scope.onmessage) throw new Error("bundle did not install the engine Worker");
    await send({ ...replay.start, type: "start", autoplay: false, prime: false });
    if (!ready) throw new Error("web Worker did not become ready");
    const request = (data: Message) => new Promise<unknown>((resolve, reject) => {
      answer = { resolve, reject };
      void send(data).catch(reject);
    });
    const call = (method: string, args: unknown[] = []) => request({ type: "call", id: 1, method, args });
    if (replay.commands?.length) {
      // Engine.command runs registered game/module callbacks only. Native
      // scripts also have core probe actions (keys, pointers, text, ...):
      // let that same parser and input injector handle them, not a TS copy.
      const escape = (word: string) => word.replace(/[\\:;]/g, "\\$&");
      const script = replay.commands.map(({ action, args = [] }) => ["0", action, ...args].map(escape).join(":")).join(";");
      const scheduled = await call("probe", ["commands", script]) as { warnings: string[] } | null;
      if (!scheduled) throw new Error("web replay commands were refused");
      for (const warning of scheduled.warnings) process.stderr.write(`WARN ${warning}\n`);
      // Pump the ordered zero-time script without consuming a simulation
      // tick. Startup/route commands must initialize bindings before raw
      // tick-zero inputs arrive, even with no capture or warm-up frames.
      const pumped = await call("frame", [0]) as { ok: boolean; reason?: string };
      if (!pumped.ok) throw new Error(pumped.reason);
    }
    // Rendering never feeds back into simulation, so a shot between ticks
    // leaves the replay's hashes exactly as they would be without it.
    const shoot = async (tick: number) => {
      for (const shot of replay.capture?.shots ?? []) {
        if (shot.tick !== tick) continue;
        const { width, height } = replay.start.offscreen!;
        for (let frame = 0; frame < replay.capture!.warmupFrames; frame++) {
          const result = await call("frame", [0]) as { ok: boolean; reason?: string };
          if (!result.ok) throw new Error(result.reason);
        }
        const deadline = performance.now() + 120_000;
        for (;;) {
          const image = await call("probe", ["capture", width, height, 0]) as { png: string } | null;
          if (image) {
            writeFileSync(shot.file, Uint8Array.from(atob(image.png), (c) => c.charCodeAt(0)));
            break;
          }
          if (performance.now() > deadline) throw new Error(`WebGPU capture timed out at tick ${tick}`);
          await new Promise((done) => setTimeout(done, 1));
        }
        if (shot.dump_ui) {
          const dump = await request({ type: "rpc", frame: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "dump", params: { what: "ui" } }) });
          if (!dump || typeof dump !== "object" || !("elements" in dump) || !Array.isArray(dump.elements)) throw new Error("WebGPU did not return dump_ui JSON");
          writeFileSync(shot.dump_ui, JSON.stringify(dump));
        }
        shots.push(shot.file);
      }
    };
    if (replay.capture && !replay.start.offscreen) throw new Error("capture needs start.offscreen dimensions and a WebGPU host");
    const hashes = [String(await call("hash"))];
    await shoot(0);
    // The pace's origin, moved on by each shot's own time (warm-up frames
    // and readback are no play time).
    let paced = performance.now();
    for (let tick = 0; tick < replay.ticks; tick++) {
      for (const input of replay.inputs ?? []) if (input.tick === tick) await send({ type: "input", event: input.event });
      const deadline = performance.now() + 30_000;
      for (;;) {
        const advanced = await call("advance", [1]) as { ok: boolean; value: number; reason?: string };
        if (!advanced.ok) throw new Error(advanced.reason);
        if (advanced.value === tick + 1) break;
        if (performance.now() >= deadline) throw new Error(`web replay stalled before tick ${tick + 1}`);
        // Async content can hold advance at the same tick. Yield for its
        // fetch to finish; never count a loading attempt as a simulation tick.
        await new Promise((done) => setTimeout(done, 0));
      }
      hashes.push(String(await call("hash")));
      // A capture shows what a player sees: its ticks keep the game's pace,
      // as a browser's frames do, so the host's fetches (a runtime bundle,
      // a streaming group's pack) land at the ticks they would for a player,
      // not only when a load holds the tick. Replays that compare hashes
      // across JS engines run as fast as they can.
      if (replay.capture) {
        const due = paced + ((tick + 1) * 1000) / (replay.start.project?.tick ?? 60);
        await new Promise((done) => setTimeout(done, Math.max(0, due - performance.now())));
      }
      const shot = performance.now();
      await shoot(tick + 1);
      paced += performance.now() - shot;
    }
    return { host: "web", jsEngine: "Bun" in globalThis ? "JavaScriptCore" : "V8", hashes, shots, ...(dawn ? { renderer: "Dawn", gpu: dawn.adapter } : {}) };
  } finally {
    try {
      if (scope.onmessage) await send({ type: "stop" });
    } finally {
      try {
        await dawn?.close();
      } finally {
        scope.onmessage = null;
        globalThis.fetch = savedFetch;
        Object.assign(console, savedConsole);
        if (savedSelf) Object.defineProperty(globalThis, "self", savedSelf);
        else Reflect.deleteProperty(globalThis, "self");
      }
    }
    if (dawn?.errors.length) throw new Error(`Dawn validation: ${dawn.errors.join("; ")}`);
  }
}

if (process.argv[1] && realpathSync(fileURLToPath(import.meta.url)) === realpathSync(resolve(process.argv[1]))) {
  try {
    const replay = JSON.parse(readFileSync(process.argv[2]!, "utf8")) as WebReplay;
    const result = await replayWeb(replay);
    console.log(JSON.stringify(result));
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  }
}
