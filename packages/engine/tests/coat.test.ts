import {beforeAll,expect,test} from "bun:test";
import {og} from "@origingame/engine";
import {loadNativeHost} from "../src/node/index.ts";

beforeAll(()=>{loadNativeHost();});

test("comb strokes project onto the scalp and the groom binds the same roots after motion",()=>{
  const surface={positions:new Float32Array([0,0,0,1,0,0,0,1,0]),normals:new Float32Array([0,0,1,0,0,2,0,0,1])};
  const stroke={start:{x:0,y:0,z:0},end:{x:1,y:0,z:0},length:2,radius:0.4};
  const r=og.procgen.coat({...surface,strokes:[stroke,{...stroke,start:stroke.end,density:0,length:3}]});
  if(!r.ok)throw Error(r.reason);
  expect([...r.value.flow]).toEqual([1,0,0,1,0,0,0,0,0]);
  expect([...r.value.density]).toEqual([1,0,1]);
  expect([...r.value.lengths]).toEqual([2,3,1]);
  const g=new og.Groom(surface,{...r.value,guides:4,strands:18,segments:5});
  const roots=g.guides.slice();
  g.step(1/60,{positions:surface.positions.map((p,i)=>i%3===2?p+0.1:p)});
  for(let i=2;i<roots.length;i+=18)expect(g.guides[i]).toBeCloseTo(roots[i]+0.1,5);
  expect(og.procgen.coat({...surface,normals:new Float32Array(9)}).ok).toBe(false);
});
