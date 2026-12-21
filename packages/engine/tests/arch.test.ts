import {beforeAll, expect, test} from "bun:test";
import {og} from "@origingame/engine";
import {loadNativeHost} from "../src/node/index.ts";

beforeAll(() => { loadNativeHost(); });

test("ruin partitions the same tagged stones and never reattaches one", () => {
  const blocks = (bytes: Uint8Array) => Array.from({length: bytes.length/32}, (_, i) =>
    Array.from(bytes.subarray(32*i, 32*i+32)).join(","));
  const build = (ruin:number) => {
    const a = og.procgen.arch({span:4, courses:6, wedges:13, seed:44, ruin});
    if (!a.ok) throw Error(a.reason);
    return a.value;
  };
  const full = build(0);
  expect(full.standing.count).toBe(25);
  expect(full.profiles.length).toBe(2);
  expect(full.profiles[1].shape[2].x).toBeGreaterThan(full.profiles[1].shape[1].x);
  const all = blocks(full.standing.instances).sort();
  let previous = new Set(all);
  for (const ruin of [0.2, 0.6, 1]) {
    const a = build(ruin);
    const intact = blocks(a.standing.instances);
    expect(intact.every(x => previous.has(x))).toBe(true);
    expect(intact.length).toBeLessThan(previous.size);
    expect([...intact,...blocks(a.detached.instances)].sort()).toEqual(all);
    previous = new Set(intact);
  }
  expect(previous.size).toBe(0);
  for (const d of [{wedges:4},{courses:0},{joint:1},{ruin:1.01}]) expect(og.procgen.arch(d).ok).toBe(false);
});
