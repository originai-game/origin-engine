import {beforeAll,expect,test} from "bun:test";
import {og} from "@origingame/engine";
import {loadNativeHost} from "../src/node/index.ts";

beforeAll(()=>{loadNativeHost();});

test("involute teeth are ordered around the bore and keep their pitch across detail levels",()=>{
  for(const teeth of [18,47,256]) for(const samples of [2,11]) {
    const r=og.procgen.gear({teeth,module:0.01,bore:0.02,samples,pressure:teeth===47?25:20});
    if(!r.ok)throw Error(r.reason);
    const {shape,holes}=r.value;
    expect(holes.length).toBe(1);
    expect(holes[0].every(p=>Math.abs(Math.hypot(p.x,p.y)-0.02)<1e-6)).toBe(true);
    const radii=shape.map(p=>Math.hypot(p.x,p.y));
    expect(Math.min(...radii)).toBeCloseTo(0.005*teeth-0.0125,5);
    expect(Math.max(...radii)).toBeCloseTo(0.005*teeth+0.01,5);
    expect(shape.length%teeth).toBe(0);
    expect(shape.every((a,i)=>{const b=shape[(i+1)%shape.length];return a.x*b.y-a.y*b.x>=-1e-6;})).toBe(true);
  }
  expect(og.procgen.gear({teeth:18,module:0.01,bore:0.08}).ok).toBe(false);
});
