import { expect, test } from "bun:test";
import { localPlatform, memoryPersistence, type PlatformAnswer, type PlatformHost, type PlatformLink } from "../src/platform-local.ts";
import { PlatformBridge } from "../src/web/shell/platform.ts";
import { MAX_FRAME, readFrames, sharedSession } from "../src/web/worker/shared.ts";
import { serverToPage, toPage } from "../src/web/worker/platform.ts";
import { PlatformCounter } from "../src/web/settle.ts";
import { deferredPlatform } from "../shell/platform.ts";
import { bootWorker } from "../src/web/shell/boot.ts";
import type { Engine } from "../src/runtime.ts";
import { rt } from "../src/runtime/state.ts";
import { encodeWire } from "../src/runtime/wire.ts";
import { checkTrace } from "../src/trace.ts";
import { callsOf } from "../src/web/worker/calls.ts";
import { Run, type Glue } from "../src/web/worker/run.ts";

test("a scripted frame starts its pipelines with a frame that does not tick, and never draws on a discarded engine", async () => {
  const run = new Run(() => {});
  const events: string[] = [];
  let settled = 0;
  run.glue = {
    og_web_pipeline_stats: () => encodeWire({ requested: 2, settled }),
    og_web_frame_kind: (_id: number, kind: string) => {
      events.push(kind);
      return encodeWire({ ok: true });
    },
    og_web_frames_in_flight: () => 0,
    og_web_frame_skipped: () => 0,
  } as unknown as Glue;
  const engine = {
    frame: (ms: number) => events.push(`draw ${ms}`),
    takeRoom: () => [],
    takeShared: () => [],
  } as unknown as Engine;
  run.engine = engine;
  run.relay = () => {};
  const frame = callsOf(run)["frame"]!;
  const first = frame(engine, [17]);
  expect(events).toEqual([]);
  settled = 2;
  await first;
  expect(events).toEqual(["prepare", "draw 0", "display", "scripted", "draw 17", "display"]);
  events.length = 0;
  settled = 0;
  const pending = frame(engine, [19]);
  run.engine = null;
  await expect(pending).rejects.toThrow("engine stopped");
  expect(events).toEqual([]);
});

test("a web trace separates preparation, scripted work and the two waits without adding a GPU fence", async () => {
  const run = new Run(() => {});
  const previous = rt.host;
  let compiling = true;
  let queued = 2;
  run.glue = {
    og_web_pipeline_stats: () => encodeWire({ requested: 3, settled: compiling ? 0 : 3 }),
    og_web_frame_kind: () => encodeWire({ ok: true }),
    og_web_frames_in_flight: () => queued--,
    og_web_frame_skipped: () => 0,
  } as unknown as Glue;
  const engine = {
    frame: (ms: number) => ({ ok: true, tick: ms ? 42 : 41, rendered: true }),
    takeRoom: () => [], takeShared: () => [],
  } as unknown as Engine;
  run.engine = engine;
  run.relay = () => {};
  try {
    rt.host = { abi: {
      og_engine_trace() {},
      og_engine_trace_take: () => encodeWire({ now: performance.now(), events: [] }),
    } } as unknown as NonNullable<typeof rt.host>;
    run.trace.turn(engine, true);
    const first = callsOf(run)["frame"]!(engine, [17]);
    compiling = false;
    await first;
    const ticket = { label: "terrain", asked: 0, dispatched: null, made: null, how: null };
    const before = run.trace.document(engine, {}, [ticket])!;
    const doc = run.trace.document(engine, {}, [{ ...ticket, asked: 1, dispatched: 4, made: performance.now(), how: "async" }])!;
    expect(before.traceEvents.find((e) => e.cat === "pipeline")?.args).toMatchObject({ queueMs: null });
    expect(doc.traceEvents.find((e) => e.cat === "pipeline")?.args).toMatchObject({ queueMs: 3 });
    expect(before.traceEvents.filter((e) => e.cat === "pipeline").map((e) => e.ph)).toEqual(["b"]);
    expect(doc.traceEvents.filter((e) => e.cat === "pipeline").map((e) => e.ph)).toEqual(["b", "e"]);
    expect(checkTrace(doc).errors).toEqual([]);
    const events = doc.traceEvents.filter((e) => e.cat === "worker");
    expect(events.map((e) => [e.ph, e.name])).toEqual([
      ["b", "wait: pipeline compilation"], ["e", "wait: pipeline compilation"],
      ["X", "prepare"], ["X", "scripted"],
      ["b", "wait: frame submission"], ["e", "wait: frame submission"],
    ]);
    expect(events[3]!.args).toMatchObject({ tick: 42 });
    expect(events[0]!.id).toBe(events[1]!.id);
    expect(events[4]!.id).toBe(events[5]!.id);
    expect(events[4]!.id).not.toBe(events[0]!.id);
    expect(queued).toBe(0);
  } finally {
    rt.host = previous;
  }
});

test("a canvas that did not take the HDR range goes back to standard range, and the page is told", () => {
  const scope = globalThis as unknown as { postMessage?: ((m: unknown) => void) | undefined };
  const own = scope.postMessage;
  const posted: unknown[] = [];
  scope.postMessage = (m) => posted.push(m);
  try {
    for (const mode of ["extended", "standard", undefined]) {
      const run = new Run(() => {});
      const ranges: boolean[] = [];
      let skipped = 1;
      run.glue = {
        og_web_frame_skipped: () => skipped,
        og_web_scene_whole: () => true,
        og_web_set_dynamic_range: (_id: number, high: boolean) => ranges.push(high),
      } as unknown as Glue;
      run.engine = {} as Engine;
      run.canvas = { getContext: () => ({ getConfiguration: () => (mode ? { toneMapping: { mode } } : {}) }) } as unknown as OffscreenCanvas;
      run.rendering = run.firstFrame = run.rangeAsked = run.highDynamicRange = true;
      run.trace.take = () => {};
      run.page.relay = () => {};
      const frame = { ok: true, rendered: true } as unknown as Parameters<Run["relay"]>[0];
      posted.length = 0;
      // Nothing was shown yet, so the canvas may still have its old range.
      run.relay(frame);
      expect([posted, ranges]).toEqual([[], []]);
      skipped = 0;
      run.relay(frame);
      run.relay(frame);
      const stayed = mode === "extended";
      expect([posted, ranges, run.highDynamicRange]).toEqual(stayed ? [[], [], true] : [[{ type: "range-standard" }], [false], false]);
    }
  } finally {
    scope.postMessage = own;
  }
});

function frameBytes(payload: Uint8Array): Uint8Array {
  const out = new Uint8Array(4 + payload.length);
  new DataView(out.buffer).setUint32(0, payload.length, true);
  out.set(payload, 4);
  return out;
}

// ── 4.5 WebTransport framing, cap, and EOF/error propagation ─────────────

test("readFrames decodes fragmented and coalesced valid frames up to MAX_FRAME", async () => {
  expect(MAX_FRAME).toBe(65_536);
  const a = new Uint8Array([1, 2, 3]);
  const b = new Uint8Array(MAX_FRAME).fill(0x5a);
  const combined = new Uint8Array(4 + a.length + 4 + b.length);
  combined.set(frameBytes(a), 0);
  combined.set(frameBytes(b), 4 + a.length);

  // Feed in tiny chunks (1 byte for first header, then 1024-byte chunks) to exercise compaction & growth.
  const chunks: Uint8Array[] = [
    combined.subarray(0, 1),
    combined.subarray(1, 2),
    combined.subarray(2, 4),
    combined.subarray(4, 7),
  ];
  for (let i = 7; i < combined.length; i += 1024) {
    chunks.push(combined.subarray(i, Math.min(i + 1024, combined.length)));
  }

  let idx = 0;
  const got: Uint8Array[] = [];
  await readFrames(
    {
      async read() {
        if (idx >= chunks.length) return { done: true };
        return { done: false, value: chunks[idx++]! };
      },
    },
    (bytes) => void got.push(bytes),
  );
  expect(got.length).toBe(2);
  expect([...got[0]!]).toEqual([1, 2, 3]);
  expect(got[1]!.length).toBe(MAX_FRAME);
  expect(got[1]![0]).toBe(0x5a);
  expect(got[1]![MAX_FRAME - 1]).toBe(0x5a);
});

test("readFrames rejects oversized frame immediately upon reading 4-byte length header before reading payload", async () => {
  const hdr = new Uint8Array(4);
  new DataView(hdr.buffer).setUint32(0, MAX_FRAME + 1, true);
  let reads = 0;
  await expect(
    readFrames(
      {
        async read() {
          reads++;
          if (reads === 1) return { done: false, value: hdr.subarray(0, 2) };
          if (reads === 2) return { done: false, value: hdr.subarray(2, 4) };
          throw new Error("payload chunk should never have been read");
        },
      },
      () => {},
    ),
  ).rejects.toThrow(/at most 65536/);
  expect(reads).toBe(2);
});

test("sharedSession WebTransport propagates stream EOF and stream errors by closing transport and delivering closed", async () => {
  const g = globalThis as unknown as { WebTransport?: unknown };
  const prevWt = g.WebTransport;

  async function runCase(mode: "eof" | "oversized"): Promise<{ closedTransport: boolean; events: unknown[] }> {
    let closedTransport = false;
    const events: unknown[] = [];
    const never = new Promise<never>(() => {});
    const fakeEngine = {
      deliverShared(ev: unknown) {
        events.push(ev);
      },
      takeShared() {
        return [];
      },
    } as unknown as Engine;

    class MockWebTransport {
      readonly ready = Promise.resolve();
      readonly closed = never;
      readonly datagrams = {
        readable: { getReader: () => ({ read: () => never }) },
        writable: { getWriter: () => ({ write: () => Promise.resolve() }) },
        maxDatagramSize: 1200,
      };
      async createBidirectionalStream() {
        let step = 0;
        return {
          readable: {
            getReader: () => ({
              async read() {
                if (step++ > 0) return { done: true };
                if (mode === "eof") return { done: true };
                const bad = new Uint8Array(4);
                new DataView(bad.buffer).setUint32(0, MAX_FRAME + 100, true);
                return { done: false, value: bad };
              },
            }),
          },
          writable: { getWriter: () => ({ write: () => Promise.resolve() }) },
        };
      }
      close() {
        closedTransport = true;
      }
    }

    g.WebTransport = MockWebTransport;
    sharedSession(fakeEngine, 0, {
      ok: true,
      url: "wss://example.test",
      token: "t",
      webtransport: { url: "https://example.test" },
    });
    await new Promise((r) => setTimeout(r, 25));
    return { closedTransport, events };
  }

  try {
    const eof = await runCase("eof");
    expect(eof.closedTransport).toBeTrue();
    expect(eof.events.some((e) => (e as { type: string }).type === "open")).toBeTrue();
    expect(eof.events.some((e) => (e as { type: string; reason?: string }).type === "closed" && (e as { reason?: string }).reason?.includes("ended"))).toBeTrue();

    const err = await runCase("oversized");
    expect(err.closedTransport).toBeTrue();
    expect(err.events.some((e) => (e as { type: string; reason?: string }).type === "closed" && (e as { reason?: string }).reason?.includes("65536"))).toBeTrue();
  } finally {
    if (prevWt === undefined) delete g.WebTransport;
    else g.WebTransport = prevWt;
  }
});

// ── 4.2 Pause-poll timer, platform-poll coalescing, and deferredPlatform ──

test("PlatformBridge resolves ad.show while paused via 16ms pause-poll timer and sends poll flag", async () => {
  const posted: Record<string, unknown>[] = [];
  const playEvents: boolean[] = [];
  const bridge = new PlatformBridge(
    (m) => void posted.push(m),
    () => 5,
    (on) => void playEvents.push(on),
  );
  try {
    const plain = localPlatform(memoryPersistence());
    bridge.setPlatform(plain);
    expect(posted.at(-1)).toMatchObject({ type: "platform-host", poll: false });

    const faked = localPlatform(memoryPersistence(), { adPumps: 2 });
    bridge.setPlatform(faked);
    expect(posted.at(-1)).toMatchObject({ type: "platform-host", poll: true });

    // Trigger ad.show: host pauses the game (play(false)) and expects poll ticks while paused.
    bridge.calls([{ request: 7, method: "ad.show", args: { kind: "rewarded", placement: "default" }, tick: 5 }]);
    expect(playEvents).toEqual([false]);

    // Even with zero Worker messages/beats, the 16ms pause-poll timer resumes and answers the ad.
    await new Promise((r) => setTimeout(r, 90));
    expect(playEvents).toEqual([false, true]);
    expect(posted.some((m) => m["type"] === "platform-answer" && m["request"] === 7)).toBeTrue();
  } finally {
    bridge.dispose();
  }
});

test("PlatformBridge clears pause timer on setPlatform and dispose and tracks #tick", async () => {
  const posted: Record<string, unknown>[] = [];
  let polls = 0;
  let seenTick = -1;
  const stallingHost: PlatformHost = {
    host: "stall",
    capabilities: ["ad.show"],
    handle(_calls, _answer, link) {
      link?.pause();
    },
    poll(link) {
      polls++;
      seenTick = link.tick;
    },
  };

  const bridge = new PlatformBridge((m) => void posted.push(m), () => 0, () => {});
  bridge.setPlatform(stallingHost);
  bridge.pollPlatform(42);
  expect(seenTick).toBe(42);

  bridge.calls([{ request: 1, method: "ad.show", args: {}, tick: 43 }]);
  expect(seenTick).toBe(43);
  await new Promise((r) => setTimeout(r, 40));
  const beforeSwitch = polls;
  expect(beforeSwitch).toBeGreaterThan(2);

  // Switching platform clears the pause timer.
  bridge.setPlatform(localPlatform(memoryPersistence()));
  await new Promise((r) => setTimeout(r, 40));
  expect(polls).toBe(beforeSwitch);

  // Re-pause and verify dispose() clears the timer too.
  bridge.setPlatform(stallingHost);
  bridge.calls([{ request: 2, method: "ad.show", args: {}, tick: 44 }]);
  bridge.dispose();
  const afterDispose = polls;
  await new Promise((r) => setTimeout(r, 40));
  expect(polls).toBe(afterDispose);
});

test("toPage and serverToPage coalesce synchronous polls into one microtask message when poll=true", async () => {
  const g = globalThis as unknown as { self?: { postMessage(m: unknown): void } };
  const prevSelf = g.self;
  const messages: Record<string, unknown>[] = [];
  g.self = { postMessage: (m) => void messages.push(m as Record<string, unknown>) };
  try {
    const counter = new PlatformCounter();
    expect(toPage("local", [], counter, false).poll).toBeUndefined();
    expect(serverToPage("http", true, "", "", false).poll).toBeUndefined();

    const p = toPage("local", [], counter, true);
    const s = serverToPage("http", true, "", "", true);
    const makeLink = (tick: number) => ({ tick, answer: () => {}, notify: () => {}, pause: () => {}, resume: () => {}, setHost: () => {} });

    p.poll!(makeLink(1));
    p.poll!(makeLink(2));
    p.poll!(makeLink(3));
    s.poll!(makeLink(10));
    s.poll!(makeLink(11));

    await Promise.resolve();
    expect(messages).toEqual([
      { type: "platform-poll", tick: 3 },
      { type: "server-poll", tick: 11 },
    ]);
  } finally {
    if (prevSelf === undefined) delete g.self;
    else g.self = prevSelf;
  }
});

test("deferredPlatform forwards both link and poll before and after ready resolves", async () => {
  let resolveReal!: (h: PlatformHost) => void;
  const ready = new Promise<PlatformHost>((r) => {
    resolveReal = r;
  });
  const deferred = deferredPlatform(ready, ["ad.show"]);
  expect(typeof deferred.poll).toBe("function");

  let paused = 0;
  let resumed = 0;
  const answers: PlatformAnswer[] = [];
  const link: PlatformLink = {
    tick: 12,
    answer: (_req, a) => void answers.push(a),
    notify: () => {},
    pause: () => void paused++,
    resume: () => void resumed++,
  };

  // Call before ready resolves: held with its link.
  deferred.handle([{ request: 1, method: "ad.show", args: { kind: "rewarded", placement: "default" }, tick: 12 }], link.answer, link);
  expect(paused).toBe(0);

  // Resolve to a polling host that requires link.pause/resume and poll.
  resolveReal(localPlatform(memoryPersistence(), { adPumps: 1 }));
  await ready;
  await Promise.resolve();

  expect(paused).toBe(1);
  // Poll forwards to real host -> resumes and answers.
  deferred.poll!(link);
  expect(resumed).toBe(1);
  expect(answers.length).toBe(1);
});

// ── 5.4 bootWorker reads ready.rate ──────────────────────────────────────

test("bootWorker keeps startup platform calls in order and requires ready.rate", async () => {
  const batches = [
    [{ request: 1, method: "store.get", args: { key: "settings" }, tick: 0 }],
    [{ request: 2, method: "store.get", args: { key: "save" }, tick: 0 }],
  ];
  function runBoot(readyMsg: Record<string, unknown>) {
    const listeners = new Set<(e: MessageEvent) => void>();
    const worker = {
      addEventListener(type: string, fn: (e: MessageEvent) => void) {
        if (type === "message") listeners.add(fn);
      },
      removeEventListener(type: string, fn: (e: MessageEvent) => void) {
        if (type === "message") listeners.delete(fn);
      },
      postMessage() {
        queueMicrotask(() => {
          for (const calls of batches) {
            for (const fn of [...listeners]) fn({ data: { type: "platform", calls } } as MessageEvent);
          }
          for (const fn of [...listeners]) fn({ data: readyMsg } as MessageEvent);
        });
      },
      terminate() {},
    } as unknown as Worker;
    const canvas = {
      clientWidth: 100,
      clientHeight: 100,
      width: 100,
      height: 100,
      transferControlToOffscreen: () => ({}),
    } as unknown as HTMLCanvasElement;
    return bootWorker({ canvas, worker, glue: "g.js", wasm: "g.wasm" });
  }

  const booted = await runBoot({ type: "ready", rate: 120, tier: "standard", transport: "message", rpc: "message" });
  expect(booted.ready.rate).toBe(120);
  expect(booted.platformCalls).toEqual(batches);

  await expect(runBoot({ type: "ready", tier: "standard" })).rejects.toThrow(/tick rate/);
});

// Chrome cuts a Worker's canvas at SDR white unless the page itself shows something HDR (shell/range.ts).
test("the Worker hears of an HDR display only while the page keeps an HDR canvas of its own up", async () => {
  const heard = new Set<() => void>();
  const range = {
    matches: false,
    addEventListener: (_: string, fn: () => void) => heard.add(fn),
    removeEventListener: (_: string, fn: () => void) => heard.delete(fn),
  };
  const turn = async (high: boolean) => {
    range.matches = high;
    for (const fn of heard) fn();
    await new Promise((done) => setTimeout(done));
  };
  // What of the page and its WebGPU is used: the canvases it shows, the devices it holds, and what the browser refuses.
  const up = new Set<unknown>();
  const devices = new Set<() => void>();
  let refuses: "" | "adapter" | "extended" = "";
  const ownerDocument = {
    createElement: () => {
      const canvas = {
        style: {},
        setAttribute() {},
        getContext: () => ({
          configure() {},
          getConfiguration: () => ({ toneMapping: { mode: refuses === "extended" ? "standard" : "extended" } }),
          getCurrentTexture: () => ({ createView() {} }),
        }),
        remove: () => up.delete(canvas),
      };
      return canvas;
    },
    body: { append: (canvas: unknown) => up.add(canvas) },
  };
  const requestDevice = async () => {
    let lose = () => {};
    const lost = new Promise<void>((done) => (lose = done));
    devices.add(lose);
    return {
      lost,
      queue: { submit() {} },
      createCommandEncoder: () => ({ beginRenderPass: () => ({ end() {} }), finish() {} }),
      destroy() {
        devices.delete(lose);
        lose();
      },
    };
  };
  const gpu = { requestAdapter: async () => (refuses === "adapter" ? null : { requestDevice }) };
  const ownGpu = Object.getOwnPropertyDescriptor(navigator, "gpu");
  Object.defineProperty(navigator, "gpu", { value: gpu, configurable: true });
  const own = globalThis.matchMedia;
  globalThis.matchMedia = ((query: string) => (query === "(dynamic-range: high)" ? range : { matches: false })) as unknown as typeof matchMedia;
  try {
    const sent: Array<Record<string, unknown>> = [];
    const listeners = new Set<(e: MessageEvent) => void>();
    const answer = (data: unknown) => {
      for (const fn of [...listeners]) fn({ data } as MessageEvent);
    };
    const worker = {
      addEventListener: (type: string, fn: (e: MessageEvent) => void) => {
        if (type === "message") listeners.add(fn);
      },
      removeEventListener: (_: string, fn: (e: MessageEvent) => void) => listeners.delete(fn),
      postMessage: (m: Record<string, unknown>) => sent.push(m),
      terminate() {},
    } as unknown as Worker;
    const canvas = { clientWidth: 100, clientHeight: 100, width: 100, height: 100, transferControlToOffscreen: () => ({}), ownerDocument } as unknown as HTMLCanvasElement;
    const booting = bootWorker({ canvas, worker, glue: "g.js", wasm: "g.wasm" });
    const now = () => [sent.splice(0).map((m) => m["high"]), up.size, devices.size];
    expect(now()).toEqual([[undefined], 0, 0]);
    await turn(true);
    expect(now()).toEqual([[true], 1, 1]);
    answer({ type: "ready", rate: 60 });
    const { unfollowRange } = await booting;
    await turn(false);
    expect(now()).toEqual([[false], 0, 0]);
    // The game's canvas stays at standard range.
    await turn(true);
    answer({ type: "range-standard" });
    expect(now()).toEqual([[true], 0, 0]);
    // A page that cannot have its canvas leaves the game's at standard range.
    for (refuses of ["adapter", "extended"] as const) {
      await turn(true);
      expect(now()).toEqual([[], 0, 0]);
    }
    refuses = "";
    // So does one that loses it.
    await turn(true);
    for (const lose of devices) lose();
    await new Promise((done) => setTimeout(done));
    expect(now()).toEqual([[true, false], 0, 0]);
    await turn(true);
    unfollowRange();
    await turn(false);
    expect(now()).toEqual([[true], 0, 0]);
  } finally {
    if (ownGpu) Object.defineProperty(navigator, "gpu", ownGpu);
    else delete (navigator as { gpu?: unknown }).gpu;
    globalThis.matchMedia = own;
  }
});
