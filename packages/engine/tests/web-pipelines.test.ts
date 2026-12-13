import { afterEach, expect, jest, test } from "bun:test";
import type { Engine } from "../src/runtime.ts";
import { encodeWire } from "../src/runtime/wire.ts";
import { callsOf } from "../src/web/worker/calls.ts";
import { currentDevice, GPU_STALL_MS, onDeviceAdapter, stopDevice, warmBusy, warmPaced, watchDevice } from "../src/web/worker/device.ts";
import { Run, type Glue } from "../src/web/worker/run.ts";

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
  return { compiler, destroy, submitted };
}

afterEach(() => {
  stopDevice();
  jest.useRealTimers();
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

test("only loss of the active device reports a failure to the page", async () => {
  const lost = jest.fn();
  onDeviceAdapter(() => {}, lost);
  const old = device();
  const active = device();
  old.destroy();
  await Promise.resolve();
  expect(lost).not.toHaveBeenCalled();
  active.destroy();
  await Promise.resolve();
  expect(lost).toHaveBeenCalledWith("WebGPU device lost: reason=destroyed message=test");
  const stopped = device();
  stopDevice();
  stopped.destroy();
  await Promise.resolve();
  expect(lost).toHaveBeenCalledTimes(1);
});

test("only a stall retires the device, not a long batch making progress", async () => {
  jest.useFakeTimers();
  const lost = jest.fn();
  onDeviceAdapter(() => {}, lost);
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
