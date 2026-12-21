import {beforeAll, expect, test} from "bun:test";
import {og} from "@origingame/engine";
import {loadNativeHost} from "../src/node/index.ts";

beforeAll(() => { loadNativeHost(); });

test("drainage wets the channel; exposed slopes shed snow and the dry substrate is recoverable", () => {
  const heights = Float32Array.from({length: 9*13}, (_,i) => 14 - Math.floor(i/9)*0.1 + Math.max(0,Math.abs(i%9-4)-1)*3);
  const ground = {columns:9, heights, spacing:{x:1,y:2},sun:{x:0,y:1,z:0}};
  const result = og.procgen.weather({...ground,snow:0.3, frost:1});
  if (!result.ok) throw Error(result.reason);
  const b = result.value;
  expect(b.moisture[94]).toBeGreaterThan(b.moisture[13]);
  expect(b.heights[94]).toBeGreaterThan(heights[94]);
  expect(b.heights[91]).toBe(heights[91]);
  for (let i = 0; i < b.control.length; i+=4) expect(b.control.subarray(i,i+4).reduce((a,v)=>a+v,0)).toBe(255);
  const dry = og.procgen.weather({...ground,rain:0,age:0});
  if (!dry.ok) throw Error(dry.reason);
  expect(dry.value.heights).toEqual(heights);
  expect(dry.value.moisture.every(x=>x===0)).toBe(true);
  expect(dry.value.control.every((x,i)=>x===(i%4===0?255:0))).toBe(true);
  expect(og.procgen.weather({...ground,columns:8}).ok).toBe(false);
});
