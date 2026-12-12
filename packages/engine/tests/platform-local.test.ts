import { expect, test } from "bun:test";
import { existsSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { localPlatform, memoryPersistence, storagePersistence, type PlatformAnswer } from "../src/platform-local.ts";
import { filePersistence } from "../src/node/platform.ts";
import { shellPlatform } from "../src/hermes/platform.ts";
import type { PlatformLink } from "../src/provider.ts";

function callOnce(host: ReturnType<typeof localPlatform>, method: string, args: Record<string, unknown>, request = 1, link?: PlatformLink): PlatformAnswer | null {
  let out: PlatformAnswer | null = null;
  host.handle([{ request, method, args, tick: 1 }], (_req, ans) => {
    out = ans;
  }, link);
  return out;
}

test("a failed store write preserves the last revision through a read timeout and retry", () => {
  const host = localPlatform(memoryPersistence(), { outcomes: { "store.set": ["ok", "offline"], "store.get": ["timeout"] } });
  const slot = { key: "journey", revision: 0, create: false };
  expect(callOnce(host, "store.set", { ...slot, value: 17 })).toMatchObject({ ok: true });
  const before = host.checkpoint();
  expect(callOnce(host, "store.set", { ...slot, value: 0 })).toMatchObject({ ok: false });
  expect(callOnce(host, "store.get", slot)).toMatchObject({ ok: false });
  expect(callOnce(host, "store.get", slot)).toMatchObject({ data: { value: 17, revision: 1 } });
  host.restore(before);
  expect(callOnce(host, "store.get", slot)).toMatchObject({ ok: false });
});

test("localPlatform persists and roundtrips lossless WireValue types (TypedArrays, -0, NaN, ±Infinity)", () => {
  const persistence = memoryPersistence();
  const host = localPlatform(persistence);
  const payload = {
    bytes: new Uint8Array([0, 1, 127, 128, 255]),
    i32: new Int32Array([-1, 0, 42]),
    u32: new Uint32Array([0, 0xffffffff]),
    f32: new Float32Array([1.5, -2.25]),
    f64: new Float64Array([Math.PI, -0, Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY]),
    negZero: -0,
    nan: Number.NaN,
    posInf: Number.POSITIVE_INFINITY,
    negInf: Number.NEGATIVE_INFINITY,
    nested: [{ ok: true, empty: new Uint8Array(0) }],
  };

  const setRes = callOnce(host, "store.set", { key: "wire", value: payload, revision: 0, create: false }, 1);
  expect(setRes).toEqual({ ok: true, data: { key: "wire", revision: 1 } });

  // Reopen a fresh localPlatform instance over the same persisted text.
  const reopened = localPlatform(persistence);
  const getRes = callOnce(reopened, "store.get", { key: "wire" }, 2);
  expect(getRes?.ok).toBeTrue();
  const got = (getRes as { ok: true; data: { value: typeof payload } }).data.value;

  expect(got.bytes).toBeInstanceOf(Uint8Array);
  expect([...got.bytes]).toEqual([0, 1, 127, 128, 255]);
  expect(got.i32).toBeInstanceOf(Int32Array);
  expect([...got.i32]).toEqual([-1, 0, 42]);
  expect(got.u32).toBeInstanceOf(Uint32Array);
  expect([...got.u32]).toEqual([0, 0xffffffff]);
  expect(got.f32).toBeInstanceOf(Float32Array);
  expect([...got.f32]).toEqual([1.5, -2.25]);
  expect(got.f64).toBeInstanceOf(Float64Array);
  expect(Object.is(got.f64[1], -0)).toBeTrue();
  expect(Number.isNaN(got.f64[2])).toBeTrue();
  expect(got.f64[3]).toBe(Number.POSITIVE_INFINITY);
  expect(got.f64[4]).toBe(Number.NEGATIVE_INFINITY);
  expect(Object.is(got.negZero, -0)).toBeTrue();
  expect(Number.isNaN(got.nan)).toBeTrue();
  expect(got.posInf).toBe(Number.POSITIVE_INFINITY);
  expect(got.negInf).toBe(Number.NEGATIVE_INFINITY);
  expect(got.nested[0]!.empty).toBeInstanceOf(Uint8Array);
  expect(got.nested[0]!.empty.length).toBe(0);
});

test("localPlatform.restore({ text: null }) clears persisted data across memoryPersistence", () => {
  const persistence = memoryPersistence();
  const host = localPlatform(persistence);
  const emptyCp = host.checkpoint();
  expect(emptyCp.text).toBeNull();

  callOnce(host, "store.set", { key: "hp", value: 100, revision: 0, create: false }, 1);
  expect(persistence.load()).not.toBeNull();
  expect(host.document().store["hp"]?.value).toBe(100);

  host.restore(emptyCp);
  expect(persistence.load()).toBeNull();
  expect(host.document().store["hp"]).toBeUndefined();
});

test("localPlatform.restore({ text: null }) clears localStorage via removeItem in storagePersistence", () => {
  const backing = new Map<string, string>();
  const removed: string[] = [];
  const g = globalThis as unknown as {
    localStorage?: { getItem(k: string): string | null; setItem(k: string, v: string): void; removeItem(k: string): void };
  };
  const prev = g.localStorage;
  g.localStorage = {
    getItem: (k) => backing.get(k) ?? null,
    setItem: (k, v) => void backing.set(k, v),
    removeItem: (k) => {
      removed.push(k);
      backing.delete(k);
    },
  };
  try {
    const persistence = storagePersistence("og.test.clear");
    const host = localPlatform(persistence);
    const emptyCp = host.checkpoint();
    callOnce(host, "store.set", { key: "k", value: "v", revision: 0, create: false }, 1);
    expect(backing.has("og.test.clear")).toBeTrue();

    host.restore(emptyCp);
    expect(removed).toEqual(["og.test.clear"]);
    expect(backing.has("og.test.clear")).toBeFalse();
    expect(persistence.load()).toBeNull();
  } finally {
    if (prev === undefined) delete g.localStorage;
    else g.localStorage = prev;
  }
});

test("localPlatform.restore({ text: null }) unlinks the file in filePersistence", () => {
  const file = join(tmpdir(), `og-platform-clear-${Date.now()}-${Math.random().toString(16).slice(2)}.ogw`);
  try {
    const persistence = filePersistence(file);
    const host = localPlatform(persistence);
    const emptyCp = host.checkpoint();
    callOnce(host, "store.set", { key: "k", value: new Uint8Array([1, 2, 3]), revision: 0, create: false }, 1);
    expect(existsSync(file)).toBeTrue();

    host.restore(emptyCp);
    expect(existsSync(file)).toBeFalse();
    expect(persistence.load()).toBeNull();
    expect(host.document().store["k"]).toBeUndefined();
  } finally {
    rmSync(file, { force: true });
  }
});

test("shellPlatform clears its persisted document on restore(null)", () => {
  let disk: string | null = null;
  let cleared = false;
  const host = shellPlatform(
    { OG_TITLE: "ClearTest" },
    {
      load: () => disk,
      save: (_game, doc) => {
        disk = doc;
        return true;
      },
      clear: () => {
        disk = null;
        cleared = true;
      },
      open: () => ({ ok: true, value: undefined }),
      call: () => new Uint8Array(0),
      warn: () => {},
    },
  ) as ReturnType<typeof localPlatform>;

  const emptyCp = host.checkpoint();
  callOnce(host, "store.set", { key: "k", value: 42, revision: 0, create: false }, 1);
  expect(disk).not.toBeNull();

  host.restore(emptyCp);
  expect(cleared).toBeTrue();
  expect(disk).toBeNull();
  expect(host.document().store["k"]).toBeUndefined();
});

test("Fake.checkpoint clones pending later state losslessly via OGWire", () => {
  const host = localPlatform(memoryPersistence(), { adPumps: 2 });
  let paused = 0;
  let resumed = 0;
  const answers: PlatformAnswer[] = [];
  const link: PlatformLink = {
    tick: 1,
    answer: (_r, a) => void answers.push(a),
    notify: () => {},
    pause: () => void paused++,
    resume: () => void resumed++,
  };
  callOnce(host, "ad.show", { kind: "rewarded", placement: "double" }, 1, link);
  expect(paused).toBe(1);
  const cp = host.checkpoint();
  // Advance past the ad to consume `later`.
  host.poll!(link);
  host.poll!(link);
  host.poll!(link);
  expect(resumed).toBe(1);
  expect(answers.length).toBe(1);

  // Restore checkpoint and verify the pending ad replays identically.
  host.restore(cp);
  host.poll!(link);
  host.poll!(link);
  host.poll!(link);
  expect(resumed).toBe(2);
  expect(answers.length).toBe(2);
});
