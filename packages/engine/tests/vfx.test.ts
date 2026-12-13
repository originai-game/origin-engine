import { afterEach, beforeEach, expect, test } from "bun:test";
import type { Entity, VfxAsset, World } from "@origingame/engine";
import { og } from "../src/index.ts";
import type { HostBinding } from "../src/runtime.ts";
import { rt } from "../src/runtime/state.ts";
import { decodeWire, encodeWire, encodeWireRefused } from "../src/runtime/wire.ts";

const world = { id: 11 } as unknown as World;
const asset = 7 as VfxAsset;
const spawn = og.vfx.spawn;
const when = ["flash", "ring"];
let previous: HostBinding | null;
let reads: number;
let spawned: unknown[];

beforeEach(() => {
  previous = rt.host;
  reads = 0;
  spawned = [];
  rt.host = { abi: {
    og_vfx_info(id: number, handle: number) {
      reads++;
      if (id !== 11 || handle !== asset) return encodeWireRefused("not loaded");
      return encodeWire({ ok: true, value: { params: ["power", "flash", "ring", "stretch"], defaults: [7, 1, 0, 2], switches: when } });
    },
    og_vfx_spawn(id: number, bytes: Uint8Array) {
      expect(id).toBe(11);
      spawned.push(decodeWire(bytes));
      return encodeWire({ ok: true, value: 42 });
    },
  } } as unknown as HostBinding;
});
afterEach(() => { rt.host = previous; });

test("positional params keep their original fast path", () => {
  const desc = { asset, params: [0, 2] };
  expect(spawn(world, desc)).toEqual({ ok: true, value: 42 as Entity });
  expect(reads).toBe(0);
  expect(spawned).toEqual([desc]);
});

test("names use declaration order; zero survives and omitted trailing values default on the host", () => {
  spawn(world, { asset, params: { flash: 0, power: 3 }, seed: 8 });
  expect(spawned).toEqual([{ asset, params: [3, 0], seed: 8 }]);
});

test("solo only changes switches, respects explicit zeros and loses to mute", () => {
  spawn(world, { asset, solo: ["ring"], params: { stretch: 4 } });
  spawn(world, { asset, solo: ["flash"], params: { power: 2, flash: 0 } });
  const params = Object.freeze([2, 3, 4]);
  spawn(world, { asset, solo: when, mute: ["ring"], params });
  expect(spawned).toEqual([
    { asset, params: [7, 0, 1, 4] },
    { asset, params: [2, 0, 0] },
    { asset, params: [2, 3, 0] },
  ]);
});

test("bad names and bad values never spawn; info refusals propagate", () => {
  expect(spawn(world, { params: {} })).toEqual({ ok: false, reason: "not loaded" });
  expect(spawn(world, { asset, params: { typo: 1 } }).ok).toBe(false);
  expect(spawn(world, { asset, mute: ["typo"] }).ok).toBe(false);
  expect(spawn(world, { asset, solo: ["power"] }).ok).toBe(false);
  expect(spawn(world, { asset, params: { power: Infinity } }).ok).toBe(false);
  expect(spawn(world, { asset, solo: when, params: [1, 2, 3, 4, 5] }).ok).toBe(false);
  expect(spawned).toEqual([]);
});
