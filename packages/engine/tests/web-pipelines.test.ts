import { afterEach, expect, jest, test } from "bun:test";
import type { Engine } from "../src/runtime.ts";
import { encodeWire } from "../src/runtime/wire.ts";
import { installTranscoder } from "../src/web/boot.ts";
import { callsOf } from "../src/web/worker/calls.ts";
import { choose, currentDevice, GPU_STALL_MS, onDeviceAdapter, stopDevice, warmBusy, warmPaced, watchDevice } from "../src/web/worker/device.ts";
import { Run, type Glue } from "../src/web/worker/run.ts";
import { Gate } from "../src/web/worker/gate.ts";
import { FrameLoop } from "../src/web/worker/loop.ts";
import type { WorkerScope } from "../src/web/worker/messages.ts";
import { ProbeRequests } from "../src/web/worker/state.ts";

function pending<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: Error) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}

function device() {
  const loss = pending<{ reason: string; message: string }>();
  const submitted = pending<void>();
  const destroy = jest.fn(() => loss.resolve({ reason: "destroyed", message: "test" }));
  const compiler = watchDevice({
    lost: loss.promise, destroy,
    queue: { submit() {}, onSubmittedWorkDone: () => submitted.promise },
  });
  return { compiler, destroy, submitted, lose: () => loss.resolve({ reason: "unknown", message: "test" }) };
}

afterEach(() => {
  stopDevice();
  jest.useRealTimers();
});

test("a free Basis worker takes the oldest waiting texture even when the first job is still running", async () => {
  const workers: Helper[] = [];
  class Helper {
    onmessage!: (event: { data: unknown }) => void;
    jobs: number[] = [];
    constructor() { workers.push(this); }
    postMessage(job: { id: number }) { this.jobs.push(job.id); }
    finish(id: number) {
      this.onmessage({ data: { type: "og-basis", id, format: "rgba8", width: 1, height: 1, levels: new Uint8Array(4), mipLevels: 1, srgb: true } });
    }
  }
  const globals = { Worker: Helper, location: { href: "https://game.invalid/worker.js" }, navigator: { hardwareConcurrency: 4 } };
  const saved = Object.getOwnPropertyDescriptors(globalThis);
  try {
    for (const [key, value] of Object.entries(globals)) Object.defineProperty(globalThis, key, { configurable: true, value });
    let send!: Parameters<Glue["og_web_set_transcoder"]>[0];
    const received: string[] = [];
    installTranscoder({
      og_web_set_transcoder(fn) { send = fn; },
      og_web_put_texture(key) { received.push(key); return encodeWire({ ok: true }); },
      og_web_put_texture_encoded() { throw new Error("unexpected encoding"); },
      og_web_retry_texture(key) { throw new Error(key); },
      og_web_fail_texture(key) { throw new Error(key); },
    }, undefined, new Uint8Array(1));
    for (const key of ["large", "small", "next"]) send(key, new Uint8Array(4), "rgba8");
    await Promise.resolve();
    workers[1]!.finish(1);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(workers.map((w) => w.jobs)).toEqual([[0], [1, 2]]);
    workers[1]!.finish(2);
    workers[0]!.finish(0);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(received).toEqual(["small", "next", "large"]);
  } finally {
    for (const key of Object.keys(globals)) {
      if (saved[key]) Object.defineProperty(globalThis, key, saved[key]!);
      else Reflect.deleteProperty(globalThis, key);
    }
  }
});

test("Apple GPUs use the bounded compiler by default and respect explicit pipeline modes", () => {
  const apple = { vendor: "apple", architecture: "apple" };
  expect(choose(undefined, apple).mode).toBe("async");
  for (const mode of ["sync", "prewarm", "async"] as const) expect(choose(mode, apple).mode).toBe(mode);
});

test("three compiles at once; rejection and a synchronous throw each release one FIFO slot", async () => {
  const { compiler } = device();
  const jobs = Array.from({ length: 6 }, () => pending<number>());
  const started: number[] = [];
  const results = Promise.allSettled(jobs.map((job, i) => compiler.compile(() => {
    started.push(i);
    if (i === 3) throw new Error("descriptor");
    return job.promise;
  })));
  expect(started).toEqual([0, 1, 2]);
  jobs[1].reject(new Error("refused"));
  await Promise.resolve();
  expect(started).toEqual([0, 1, 2, 3]);
  await Promise.resolve();
  expect(started).toEqual([0, 1, 2, 3, 4]);
  jobs.forEach((job, i) => job.resolve(i));
  expect((await results).map((r) => r.status === "fulfilled" ? r.value : r.reason.message)).toEqual([0, "refused", 2, "descriptor", 4, 5]);
});

test("loss cancels running and queued jobs; late results and warm fences cannot release the replacement's slots", async () => {
  const old = device();
  const late = pending<void>();
  const make = jest.fn(() => late.promise);
  const results = Promise.allSettled(Array.from({ length: 5 }, () => old.compiler.compile(make)));
  warmPaced(() => true);
  old.destroy();
  expect((await results).every((r) => r.status === "rejected" && r.reason.name === "OgPipelineCancelled")).toBe(true);
  await expect(old.compiler.compile(make)).rejects.toThrow("device lost");
  const replacement = device();
  for (let i = 0; i < 3; i++) warmPaced(() => true);
  old.submitted.resolve();
  late.reject(new Error("too late"));
  await Promise.resolve();
  expect(make).toHaveBeenCalledTimes(3);
  expect(warmBusy()).toBe(true);
  replacement.submitted.resolve();
  await Promise.resolve();
  expect(warmBusy()).toBe(false);
  expect(await replacement.compiler.compile(async () => 7)).toBe(7);
});

test("device loss leaves the frame loop alive to recover the renderer", async () => {
  const crash = jest.fn();
  onDeviceAdapter(() => {}, crash, () => {});
  const old = device();
  const active = device();
  old.destroy();
  await Promise.resolve();
  expect(currentDevice()).toBe(active.compiler);
  active.destroy();
  await Promise.resolve();
  expect(currentDevice()).toBeNull();
  const stopped = device();
  stopDevice();
  stopped.destroy();
  await Promise.resolve();
  expect(crash).not.toHaveBeenCalled();
});

test("a played frame is put off, and its time owed, while the GPU is frames behind", () => {
  let inFlight = 4, onDisplay: (t: number) => void = () => {};
  const present = jest.fn((_now: number) => ({ ok: true, drawn: true, rendered: false }));
  const run = new Run(() => {});
  run.engine = { id: 1, present } as unknown as Engine;
  run.playing = true;
  run.pumpInput = run.relay = run.flushLog = () => {};
  run.glue = { og_web_frames_in_flight: () => inFlight } as unknown as Glue;
  const scope = globalThis as unknown as { requestAnimationFrame?: unknown };
  const own = scope.requestAnimationFrame;
  scope.requestAnimationFrame = (f: typeof onDisplay) => { onDisplay = f; return 1; };
  const post = jest.spyOn(globalThis, "postMessage").mockImplementation(() => {});
  try {
    new FrameLoop(run, { warmCovered() {} } as unknown as Gate).schedule();
    onDisplay(16);
    expect(present).not.toHaveBeenCalled();
    inFlight = 1;
    onDisplay(32);
    expect(present.mock.calls).toEqual([[32]]);
  } finally {
    post.mockRestore();
    scope.requestAnimationFrame = own;
  }
});

test("a canvas the browser lost is replaced, and the page's display frames then pace the loop", async () => {
  jest.useFakeTimers();
  let inFlight = 0;
  const replaced: unknown[][] = [];
  const present = jest.fn(() => ({ ok: true, drawn: true, rendered: false }));
  const run = new Run(() => {});
  run.engine = { id: 1, present } as unknown as Engine;
  run.canvas = {} as OffscreenCanvas;
  run.playing = true;
  run.pumpInput = run.relay = run.flushLog = () => {};
  run.glue = { og_web_frames_in_flight: () => inFlight, og_web_replace_canvas: (...a: unknown[]) => replaced.push(a) } as unknown as Glue;
  const loop = new FrameLoop(run, { warmCovered() {} } as unknown as Gate);
  onDeviceAdapter(() => {}, () => {}, () => loop.canvasLost());
  const scope = globalThis as unknown as { requestAnimationFrame?: unknown };
  const own = scope.requestAnimationFrame;
  // Chrome after its GPU process died: asked, never answered.
  const asked = scope.requestAnimationFrame = jest.fn();
  const post = jest.spyOn(globalThis, "postMessage").mockImplementation(() => {});
  const vsyncs = () => post.mock.calls.filter(([m]) => m.type === "vsync").length;
  try {
    loop.schedule();
    const destroyed = device();
    destroyed.destroy();
    await Promise.resolve();
    expect(replaced).toEqual([]);
    device().lose();
    await Promise.resolve();
    expect(replaced).toEqual([[1]]);
    expect(post.mock.calls.filter(([m]) => m.type === "canvas-lost")).toHaveLength(1);
    const next = {} as OffscreenCanvas;
    loop.canvas(next);
    expect(run.canvas).toBe(next);
    expect(replaced[1]).toEqual([1, next]);
    expect(vsyncs()).toBe(1);
    loop.vsync(16);
    expect(present).toHaveBeenCalledTimes(1);
    expect(vsyncs()).toBe(2);
    // The display is faster than the GPU: the queue stays bounded.
    inFlight = 2;
    loop.vsync(32);
    expect(present).toHaveBeenCalledTimes(1);
    inFlight = 1;
    loop.vsync(48);
    expect(present).toHaveBeenCalledTimes(2);
    // A hidden page sends no display frame, and nothing else drives the clock.
    jest.advanceTimersByTime(60_000);
    expect(present).toHaveBeenCalledTimes(2);
    expect(asked).toHaveBeenCalledTimes(1);
  } finally {
    post.mockRestore();
    scope.requestAnimationFrame = own;
  }
});

test("timer frames run while the display sends none leave one frame a display frame once it is back", () => {
  jest.useFakeTimers();
  const run = new Run(() => {});
  run.engine = { id: 1, presentResume() {} } as unknown as Engine;
  run.pumpInput = run.flushLog = () => {};
  Object.defineProperty(run.probes, "waiting", { get: () => 1 });
  run.probes.retry = run.probes.drain = () => {};
  const loop = new FrameLoop(run, { warmCovered() {} } as unknown as Gate);
  const scope = globalThis as unknown as { requestAnimationFrame?: unknown };
  const own = scope.requestAnimationFrame;
  const asked: Array<(t: number) => void> = [];
  scope.requestAnimationFrame = (fn: (t: number) => void) => asked.push(fn);
  try {
    loop.schedule();
    jest.advanceTimersByTime(1000);
    for (let i = 0; i < 3; i++) for (const fn of asked.splice(0)) fn(1000 + i * 16);
    expect(asked).toHaveLength(1);
  } finally {
    scope.requestAnimationFrame = own;
  }
});

test("only a stall retires the device, not a long batch making progress", async () => {
  jest.useFakeTimers();
  const lost = jest.fn();
  onDeviceAdapter(() => {}, lost, () => {});
  const { compiler, destroy } = device();
  const one = pending<void>();
  const hung = pending<void>();
  const results = Promise.allSettled([compiler.compile(() => one.promise), compiler.compile(() => hung.promise)]);
  jest.advanceTimersByTime(GPU_STALL_MS - 1);
  one.resolve();
  await Promise.resolve();
  jest.advanceTimersByTime(GPU_STALL_MS - 1);
  expect(destroy).toHaveBeenCalledTimes(0);
  jest.advanceTimersByTime(1);
  expect(destroy).toHaveBeenCalledTimes(1);
  expect((await results).map((r) => r.status)).toEqual(["fulfilled", "rejected"]);
  expect(lost).toHaveBeenCalledTimes(1);
  expect(lost).toHaveBeenCalledWith("WebGPU pipeline compilation stalled");
});

test("destroy drops tickets before cancelling and drains callbacks even with stale wasm counts", async () => {
  const run = new Run(() => {});
  const events: string[] = [];
  run.engine = { destroy: () => events.push("drop") } as unknown as Engine;
  run.glue = { og_web_pipeline_stats: () => encodeWire({ requested: 3, settled: 0 }) } as unknown as Glue;
  const old = device();
  const hung = pending<void>();
  const make = jest.fn(() => hung.promise);
  void Promise.allSettled(Array.from({ length: 4 }, () => old.compiler.compile(make))).then(() => events.push("settled"));
  await run.destroy();
  expect(run.glue).toBeNull();
  expect(events).toEqual(["drop", "settled"]);
  expect(make).toHaveBeenCalledTimes(3);
  const replacement = device();
  old.destroy();
  hung.resolve();
  await Promise.resolve();
  expect(currentDevice()).toBe(replacement.compiler);
});

test("a driven gate retry prepares the scripted variants and restores display mode", () => {
  const run = new Run(() => {});
  const events: string[] = [];
  run.driven = true;
  run.engine = { frame() { events.push("draw"); return { ok: true, rendered: false }; } } as unknown as Engine;
  run.glue = { og_web_frames_in_flight: () => 0, og_web_frame_kind(_: number, kind: string) { events.push(kind); return encodeWire({ ok: true }); } } as unknown as Glue;
  run.relay = run.flushLog = () => {};
  new Gate(run).present();
  expect(events).toEqual(["prepare", "draw", "display"]);
});

test("a trapped frame preserves its first error without re-entering the borrowed renderer", () => {
  const run = new Run(() => {});
  run.engine = { id: 1 } as Engine;
  const events: string[] = [];
  run.glue = { og_web_frame_kind(_: number, kind: string) {
    events.push(kind);
    if (kind === "display") throw new Error("already borrowed");
    return encodeWire({ ok: true });
  } } as unknown as Glue;
  expect(() => run.probeCall(() => { throw new Error("GPU mapping failed"); })).toThrow("GPU mapping failed");
  expect(events).toEqual(["scripted"]);
});

test("a crash names the allocation that failed and leaves the engine alone, and any other keeps its panic and its log", () => {
  const scope = globalThis as unknown as { self?: unknown };
  const was = { self: scope.self, error: console.error };
  const crash = (refused: number, message = "unreachable") => {
    const posted: Array<{ type: string; message?: string; lines?: string[] }> = [];
    const said: unknown[] = [];
    scope.self = { postMessage: (m: (typeof posted)[number]) => posted.push(m) };
    console.error = (line: unknown) => said.push(line);
    const run = new Run(() => {});
    run.ready = true;
    run.engine = { id: 1, takeLog: () => [{ tick: 7, warning: true, text: "a last word" }] } as unknown as Engine;
    run.glue = {
      og_web_refused_allocation: () => refused,
      og_web_panic: () => encodeWire({ kind: "panic", message: "boom", location: "a.rs:1:2", tick: 7, lane: null }),
    } as unknown as Glue;
    run.crash(message);
    return { said, logged: posted.flatMap((m) => m.lines ?? []), why: posted.find((m) => m.type === "crash")?.message };
  };
  try {
    const memory = "out of memory: an allocation of 53056640 bytes failed";
    expect(crash(53_056_640)).toEqual({ said: [`${memory}\nunreachable`], logged: [], why: memory });
    const other = { said: [], logged: ["tick 7: warning: a last word"], why: "panic at tick 7: boom (a.rs:1:2)" };
    expect(crash(0)).toEqual(other);
    // An allocation something went on without does not explain a later error.
    expect(crash(53_056_640, "system 'walk' threw")).toEqual(other);
  } finally {
    scope.self = was.self;
    console.error = was.error;
  }
});

test("only outstanding queue work extends a pending capture, bounded by the GPU deadline", async () => {
  jest.useFakeTimers();
  const replies: unknown[] = [];
  const probes = new ProbeRequests({
    engine: () => ({ world: { tick: 7 } }) as unknown as Engine,
    call: () => '{"result":null}', rendering: () => true, captureReady: () => true, unmade: () => [], crash: () => {}, schedule: () => {},
  }, (message) => replies.push(JSON.parse(String(message.frame))));
  const { submitted } = device();
  probes.serve('{"method":"capture","id":1}', false);
  jest.advanceTimersByTime(GPU_STALL_MS - 1);
  probes.retry();
  expect(probes.waiting).toBe(1);
  jest.advanceTimersByTime(1);
  probes.retry();
  expect(replies).toMatchObject([{ id: 1, error: { code: -32603 } }]);
  probes.serve('{"method":"capture","id":2}', false);
  jest.advanceTimersByTime(24_000);
  submitted.resolve();
  await Promise.resolve();
  probes.retry();
  expect(probes.waiting).toBe(1);
  jest.advanceTimersByTime(20_000);
  probes.retry();
  expect(probes.waiting).toBe(0);
});

test("a failed GPU cannot supply review frames or transfer pending captures to its replacement", () => {
  const replies: unknown[] = [];
  const call = jest.fn(() => '{"result":null}');
  const probes = new ProbeRequests({
    engine: () => ({ world: { tick: 7 } }) as unknown as Engine,
    call, rendering: () => true, captureReady: () => true, unmade: () => [], crash: () => {}, schedule: () => {},
  }, (message) => replies.push(JSON.parse(String(message.frame))));
  const { compiler } = device();
  probes.serve('{"method":"capture","id":1}', false);
  compiler.renderError = new Error("invalid pipeline");
  probes.retry();
  probes.serve('{"method":"marks","id":2}', false);
  probes.serve('{"method":"capture_strip","id":5}', false);
  probes.serve('{"method":"capture_views","id":6}', false);
  probes.serve('{"method":"hash","id":3}', false);
  device();
  probes.serve('{"method":"sweep","id":4}', false);
  device();
  probes.retry();
  expect(call).toHaveBeenCalledTimes(3);
  expect(replies).toMatchObject([
    { id: 1, error: { message: "invalid pipeline" } }, { id: 2, error: { message: "invalid pipeline" } },
    { id: 5, error: { message: "invalid pipeline" } }, { id: 6, error: { message: "invalid pipeline" } },
    { result: null }, { id: 4, error: { message: "WebGPU device lost or replaced during capture" } },
  ]);
});

test("filmstrips may step between readbacks; a camera series must stay on the same tick", () => {
  const replies: unknown[] = [];
  const world = { tick: 7 };
  let stripCalls = 0;
  const probes = new ProbeRequests({
    engine: () => ({ world }) as unknown as Engine,
    call: (frame) => {
      if (JSON.parse(frame).method === "capture_strip") {
        if (++stripCalls === 2) world.tick += 2;
        if (stripCalls === 3) return '{"result":{"tiles":[]}}';
      }
      return '{"result":null}';
    },
    rendering: () => true, captureReady: () => true, unmade: () => [], crash: () => {}, schedule: () => {},
  }, (message) => replies.push(JSON.parse(String(message.frame))));
  device();
  probes.serve('{"method":"capture_views","id":2}', false);
  probes.serve('{"method":"capture_strip","id":1}', false);
  expect(probes.waiting).toBe(2);
  probes.retry();
  probes.retry();
  expect(replies).toMatchObject([{ id: 2, error: { code: -32603 } }, { result: { tiles: [] } }]);
});

test("the gate drains upload slices during compilation and stops drawing when they stall", () => {
  jest.useFakeTimers();
  const run = new Run(() => {});
  const draw = jest.fn(() => ({ ok: true, rendered: true }));
  run.engine = { frame: draw, takeRoom: () => [], takeShared: () => [] } as unknown as Engine;
  run.rendering = true;
  run.flushLog = () => {};
  let meshes = 2, settled = 0;
  run.glue = {
    og_web_frames_in_flight: () => 0,
    // A third, speculative pipeline remains pending throughout startup.
    og_web_pipeline_stats: () => encodeWire({ requested: 3, settled, framePending: 2 - settled }),
    og_web_frame_skipped: () => 2 - settled,
    og_web_meshes_deferred: () => meshes,
  } as unknown as Glue;
  const post = jest.spyOn(globalThis, "postMessage").mockImplementation(() => {});
  try {
    new Gate(run).present();
    meshes = 1;
    jest.advanceTimersByTime(32);
    expect(draw).toHaveBeenCalledTimes(3);
    jest.advanceTimersByTime(200);
    expect(draw).toHaveBeenCalledTimes(3);
    expect(run.firstFrame).toBe(false);
    settled = 1;
    jest.advanceTimersByTime(50);
    expect(draw).toHaveBeenCalledTimes(4);
    jest.advanceTimersByTime(100);
    expect(draw).toHaveBeenCalledTimes(4);
    expect(run.firstFrame).toBe(false);
    meshes = 0;
    jest.advanceTimersByTime(50);
    expect(run.firstFrame).toBe(false);
    settled = 2;
    jest.advanceTimersByTime(50);
    expect(draw).toHaveBeenCalledTimes(5);
    expect(run.firstFrame).toBe(true);
  } finally {
    post.mockRestore();
  }
});

test("the page counts pipelines on while the GPU still draws the frames before", () => {
  jest.useFakeTimers();
  const run = new Run(() => {});
  const draw = jest.fn(() => ({ ok: true, rendered: true }));
  run.engine = { id: 1, frame: draw, takeRoom: () => [], takeShared: () => [] } as unknown as Engine;
  run.rendering = true;
  run.flushLog = () => {};
  run.bitmapPending = 0;
  let settled = 1, inFlight = 0;
  run.glue = {
    og_web_pipeline_stats: () => encodeWire({ requested: 5, settled, framePending: 0 }),
    og_web_frame_skipped: () => 1,
    og_web_frames_in_flight: () => inFlight,
  } as unknown as Glue;
  const post = jest.spyOn(globalThis, "postMessage").mockImplementation(() => {});
  try {
    new Gate(run).present();
    inFlight = 2;
    settled = 4;
    jest.advanceTimersByTime(100);
    expect(draw).toHaveBeenCalledTimes(1);
    expect(post.mock.calls.at(-1)![0]).toMatchObject({ type: "progress", count: [4, 5] });
  } finally {
    post.mockRestore();
  }
});

test("the first frame does not wait for a speculative pipeline after uploads finish", () => {
  jest.useFakeTimers();
  const run = new Run(() => {});
  run.engine = { frame: () => ({ ok: true, rendered: true }), takeRoom: () => [], takeShared: () => [] } as unknown as Engine;
  run.rendering = true;
  run.flushLog = () => {};
  let framePending = 1;
  run.glue = {
    og_web_frames_in_flight: () => 0,
    og_web_pipeline_stats: () => encodeWire({ requested: 2, settled: 1 - framePending, framePending }),
    og_web_frame_skipped: () => framePending,
  } as unknown as Glue;
  const post = jest.spyOn(globalThis, "postMessage").mockImplementation(() => {});
  try {
    new Gate(run).present();
    expect(run.firstFrame).toBe(false);
    framePending = 0;
    jest.advanceTimersByTime(50);
    expect(run.firstFrame).toBe(true);
  } finally {
    post.mockRestore();
  }
});

test("a complete scripted draw reports the first frame once and retires the gate retry", async () => {
  jest.useFakeTimers();
  const run = new Run(() => {});
  const draw = jest.fn(() => ({ ok: true, rendered: true }));
  const engine = { frame: draw, takeRoom: () => [], takeShared: () => [] } as unknown as Engine;
  run.engine = engine;
  run.rendering = true;
  run.flushLog = () => {};
  let skipped = 1, textures = 1, fonts = 1;
  run.glue = {
    og_web_frame_kind: () => encodeWire({ ok: true }),
    og_web_frame_skipped: () => skipped,
    og_web_textures_deferred: () => textures,
    og_web_fonts_pending: () => fonts,
    og_web_frames_in_flight: () => 0,
  } as unknown as Glue;
  const post = jest.spyOn(globalThis, "postMessage").mockImplementation(() => {});
  try {
    new Gate(run).present();
    const frame = () => callsOf(run)["frame"]!(engine, [17]);
    skipped = 0;
    await frame();
    expect(run.firstFrame).toBe(false);
    textures = 0;
    await frame();
    expect(run.firstFrame).toBe(false);
    fonts = 0;
    await frame();
    expect(run.firstFrame).toBe(true);
    await frame();
    const draws = draw.mock.calls.length;
    jest.advanceTimersByTime(50);
    expect(draw).toHaveBeenCalledTimes(draws);
    expect(post.mock.calls.filter(([message]) => message.first)).toHaveLength(1);
  } finally {
    post.mockRestore();
  }
});

test("only rendered, unskipped frames transfer a bitmap, including frames after the first", () => {
  const run = new Run(() => {});
  run.rendering = true;
  run.bitmapPending = 0;
  let skipped = 1;
  run.glue = { og_web_frame_skipped: () => skipped } as unknown as Glue;
  const image = {} as ImageBitmap;
  const transferToImageBitmap = jest.fn(() => image);
  run.canvas = { transferToImageBitmap } as unknown as OffscreenCanvas;
  const post = jest.spyOn(globalThis as unknown as WorkerScope, "postMessage").mockImplementation(() => {});
  try {
    const relay = (rendered: boolean) => run.relay({ ok: true, rendered } as ReturnType<Engine["frame"]>);
    relay(true);
    skipped = 0;
    relay(false);
    expect(transferToImageBitmap).not.toHaveBeenCalled();
    expect(run.bitmapPending).toBe(0);
    relay(true);
    relay(true);
    expect(transferToImageBitmap).toHaveBeenCalledTimes(2);
    expect(run.bitmapPending).toBe(2);
    expect(post.mock.calls.filter(([, transfer]) => transfer)).toEqual([
      [{ type: "bitmap", image }, [image]],
      [{ type: "bitmap", image }, [image]],
    ]);
    expect(post.mock.calls.filter(([m]) => (m as { first?: boolean }).first)).toHaveLength(1);
  } finally {
    post.mockRestore();
  }
});

test("bitmap frames wait for both the page and GPU before drawing again", async () => {
  jest.useFakeTimers();
  const run = new Run(() => {});
  const draw = jest.fn(() => ({ ok: true, rendered: true }));
  const engine = { frame: draw, takeRoom: () => [], takeShared: () => [] } as unknown as Engine;
  run.engine = engine;
  run.prepared = { engine, device: currentDevice() };
  run.bitmapPending = 2;
  let gpu = 0;
  run.glue = {
    og_web_frame_kind: () => encodeWire({ ok: true }),
    og_web_frames_in_flight: () => gpu,
  } as unknown as Glue;
  run.relay = () => {};
  const frame = callsOf(run)["frame"]!(engine, [17]);
  await Promise.resolve();
  jest.advanceTimersByTime(2);
  expect(draw).not.toHaveBeenCalled();
  run.bitmapPending = 1;
  gpu = 2;
  await Promise.resolve();
  jest.advanceTimersByTime(2);
  await Promise.resolve();
  expect(draw).not.toHaveBeenCalled();
  gpu = 1;
  jest.advanceTimersByTime(2);
  await frame;
  expect(draw).toHaveBeenCalledTimes(1);
});

test("scripted waits reject stalled counters, device changes and teardown during frame pacing", async () => {
  jest.useFakeTimers();
  const run = new Run(() => {});
  const draw = jest.fn((_ms: number) => {});
  const engine = { frame: draw, takeRoom: () => [], takeShared: () => [], destroy() {} } as unknown as Engine;
  run.engine = engine;
  run.relay = () => {};
  const pacing = pending<void>();
  let requested = 1;
  run.glue = {
    og_web_pipeline_stats: () => encodeWire({ requested, settled: 0 }),
    og_web_frame_skipped: () => 0,
    og_web_frame_kind: () => encodeWire({ ok: true }),
    og_web_frames_in_flight: () => { pacing.resolve(); return 2; },
  } as unknown as Glue;
  const frame = () => callsOf(run)["frame"]!(engine, [17]);
  const stalled = frame();
  jest.advanceTimersByTime(GPU_STALL_MS);
  await expect(stalled).rejects.toThrow("stalled");
  device();
  const replaced = frame();
  device();
  jest.advanceTimersByTime(16);
  await expect(replaced).rejects.toThrow("device lost or replaced");
  expect(draw).toHaveBeenCalledTimes(0);
  requested = 0;
  const waiting = frame();
  await pacing.promise;
  expect(draw).toHaveBeenCalledTimes(2);
  const stopped = run.destroy();
  jest.advanceTimersByTime(2);
  await stopped;
  await expect(waiting).rejects.toThrow("engine stopped");
});

test("a capture waits while pipelines are being made, then answers; one that makes none names them", async () => {
  jest.useFakeTimers();
  const replies: unknown[] = [];
  let ready = false;
  const call = jest.fn(() => '{"id":1,"result":{"png":""}}');
  const crash = jest.fn();
  const probes = new ProbeRequests({
    engine: () => ({ world: { tick: 7 } }) as unknown as Engine,
    call, rendering: () => true, captureReady: () => ready, unmade: () => ["sky", "pbr"], crash, schedule: () => {},
  }, (message) => replies.push(JSON.parse(String(message.frame))));
  const { compiler } = device();
  probes.serve('{"method":"capture","id":1}', false);
  for (let i = 0; i < 3; i++) {
    jest.advanceTimersByTime(GPU_STALL_MS - 1);
    await compiler.compile(async () => i);
    probes.retry();
  }
  expect(probes.waiting).toBe(1);
  expect(call).not.toHaveBeenCalled();
  ready = true;
  probes.retry();
  expect(replies).toEqual([{ id: 1, result: { png: "" } }]);
  ready = false;
  probes.serve('{"method":"capture","id":2}', false);
  jest.advanceTimersByTime(GPU_STALL_MS);
  probes.retry();
  expect(replies[1]).toMatchObject({ id: 2, error: { message: expect.stringContaining("sky, pbr") } });
  expect(probes.waiting).toBe(0);
  expect(call).toHaveBeenCalledTimes(1);
  expect(crash).not.toHaveBeenCalled();
});
