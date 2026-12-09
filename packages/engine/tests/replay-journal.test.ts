import { expect, test } from "bun:test";
import { createHandedHosts, deliverHanded, JOURNAL_KINDS, type PlatformHanded, type ReplayJournalAbi } from "../src/node/replay.ts";
import { decodeWire, TAG_OK_VOID } from "../src/runtime/wire.ts";

function makeMockAbi() {
  const calls: Array<{ fn: string; engine: number; request?: number; value: unknown }> = [];
  const abi: ReplayJournalAbi = {
    og_platform_set_host(engine, info) {
      calls.push({ fn: "og_platform_set_host", engine, value: decodeWire(info) });
    },
    og_platform_answer(engine, request, answer) {
      calls.push({ fn: "og_platform_answer", engine, request, value: decodeWire(answer) });
      return true;
    },
    og_platform_chunk(engine, request, chunk) {
      calls.push({ fn: "og_platform_chunk", engine, request, value: decodeWire(chunk) });
      return true;
    },
    og_platform_notify(engine, notice) {
      calls.push({ fn: "og_platform_notify", engine, value: decodeWire(notice) });
      return true;
    },
    og_shared_deliver(engine, event) {
      calls.push({ fn: "og_shared_deliver", engine, value: decodeWire(event) });
      return new Uint8Array([TAG_OK_VOID]);
    },
    og_server_set_host(engine, info) {
      calls.push({ fn: "og_server_set_host", engine, value: decodeWire(info) });
    },
    og_server_answer(engine, request, answer) {
      calls.push({ fn: "og_server_answer", engine, request, value: decodeWire(answer) });
      return true;
    },
    og_server_notify(engine, notice) {
      calls.push({ fn: "og_server_notify", engine, value: decodeWire(notice) });
      return true;
    },
  };
  return { abi, calls };
}

test("replay routes all 8 og.platform.journal kinds explicitly and gates answers/chunks on asked requests", () => {
  expect([...JOURNAL_KINDS]).toEqual([
    "host",
    "answer",
    "chunk",
    "notice",
    "shared",
    "server_host",
    "server_answer",
    "server_notice",
  ]);

  const entries: PlatformHanded[] = [
    { tick: 0, kind: "host", request: 0, value: { host: "local", capabilities: ["store.get"] } },
    { tick: 0, kind: "server_host", request: 0, value: { host: "http", connected: true, player: "p1", name: "P1" } },
    { tick: 1, kind: "chunk", request: 10, value: { seq: 0, data: { delta: "hi" }, done: true } },
    { tick: 1, kind: "answer", request: 10, value: { ok: true, data: { value: new Uint8Array([1, 2]) } } },
    { tick: 1, kind: "notice", request: 0, value: { kind: "host", data: { n: 1 } } },
    { tick: 2, kind: "shared", request: 0, value: { type: "message", bytes: new Uint8Array([9, 8]) } },
    { tick: 2, kind: "server_answer", request: 20, value: { ok: true, data: { gold: 50 } } },
    { tick: 3, kind: "server_notice", request: 0, value: { name: "raid", data: { boss: "dragon" } } },
  ];

  const { abi, calls } = makeMockAbi();
  const { platform, server } = createHandedHosts(entries, 7, () => abi);
  const pLink = (tick: number) => ({ tick, answer: () => {}, notify: () => {}, pause: () => {}, resume: () => {} });
  const sLink = (tick: number) => ({ tick, answer: () => {}, notify: () => {}, setHost: () => {} });

  // Tick 0: host and server_host delivered immediately.
  platform.poll!(pLink(0));
  expect(calls.map((c) => c.fn)).toEqual(["og_platform_set_host", "og_server_set_host"]);

  // Tick 1 before platform request 10 is asked: chunk and answer must wait (and notice behind them waits in order).
  platform.poll!(pLink(1));
  expect(calls.length).toBe(2);

  // Request 10 is issued -> chunk, answer and notice deliver cleanly.
  platform.handle([{ request: 10, method: "store.get", args: { key: "x" }, tick: 1 }], () => {});
  platform.poll!(pLink(1));
  expect(calls.map((c) => c.fn)).toEqual([
    "og_platform_set_host",
    "og_server_set_host",
    "og_platform_chunk",
    "og_platform_answer",
    "og_platform_notify",
  ]);
  expect(calls[2]!.request).toBe(10);
  expect(calls[3]!.request).toBe(10);

  // Tick 2 before server request 20 is asked: shared delivers, server_answer waits.
  platform.poll!(pLink(2));
  expect(calls.map((c) => c.fn)).toEqual([
    "og_platform_set_host",
    "og_server_set_host",
    "og_platform_chunk",
    "og_platform_answer",
    "og_platform_notify",
    "og_shared_deliver",
  ]);

  // Server request 20 is handled by handedServerHost (never replies `unavailable`), then server_answer delivers.
  const directAnswers: unknown[] = [];
  server.handle([{ request: 20, kind: "query", method: "gold.get", args: {}, idempotencyKey: "t2-r20", tick: 2 }], (_r, a) => {
    directAnswers.push(a);
  });
  expect(directAnswers).toEqual([]);
  server.poll!(sLink(2));
  expect(calls.at(-1)).toMatchObject({ fn: "og_server_answer", engine: 7, request: 20, value: { ok: true, data: { gold: 50 } } });

  // Tick 3: server_notice delivers.
  server.poll!(sLink(3));
  expect(calls.at(-1)).toMatchObject({ fn: "og_server_notify", engine: 7, value: { name: "raid", data: { boss: "dragon" } } });
});

test("deliverHanded throws an explicit error on unknown journal kind (never silently routes to notify)", () => {
  const { abi, calls } = makeMockAbi();
  const bad = { tick: 1, kind: "mystery_kind", request: 0, value: {} } as unknown as PlatformHanded;
  expect(() => deliverHanded(abi, 1, bad)).toThrow(/unknown platform journal kind 'mystery_kind'/);
  expect(calls).toEqual([]);
});
