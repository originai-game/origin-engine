import {beforeAll,expect,test} from "bun:test";
import {og} from "@origingame/engine";
import {loadNativeHost} from "../src/node/index.ts";
import {createEngine,type GameToken} from "../src/runtime.ts";

beforeAll(()=>{loadNativeHost();});

test("comb strokes project onto the scalp and the groom binds the same roots after motion",()=>{
  const surface={positions:new Float32Array([0,0,0,1,0,0,0,1,0]),normals:new Float32Array([0,0,1,0,0,2,0,0,1])};
  const stroke={start:{x:0,y:0,z:0},end:{x:1,y:0,z:0},length:2,radius:0.4};
  const r=og.procgen.coat({...surface,strokes:[stroke,{...stroke,start:stroke.end,density:0,length:3}]});
  if(!r.ok)throw Error(r.reason);
  expect([...r.value.flow]).toEqual([1,0,0,1,0,0,0,0,0]);
  expect([...r.value.density]).toEqual([1,0,1]);
  expect([...r.value.lengths]).toEqual([2,3,1]);
  const made=createEngine(og.game({systems:[]}) as unknown as GameToken);
  if(!made.ok)throw Error(made.reason);
  const {world}=made.value;
  const coat=og.groom.create(world,surface,{...r.value,guides:4,strands:18,segments:5});
  if(!coat.ok)throw Error(coat.reason);
  const guides=()=>{const g=og.groom.guides(world,coat.value);if(!g.ok)throw Error(g.reason);return g.value;};
  const roots=guides();
  og.groom.step(world,coat.value,1/60,{positions:surface.positions.map((p,i)=>i%3===2?p+0.1:p)});
  const moved=guides();
  for(let i=2;i<roots.length;i+=18)expect(moved[i]).toBeCloseTo(roots[i]!+0.1,5);
  made.value.destroy();
  expect(og.procgen.coat({...surface,normals:new Float32Array(9)}).ok).toBe(false);
});
