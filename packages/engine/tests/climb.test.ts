import {beforeAll,expect,test} from "bun:test";
import {og} from "@origingame/engine";
import {loadNativeHost} from "../src/node/index.ts";

beforeAll(()=>{loadNativeHost();});

type Desc=Parameters<typeof og.procgen.climb>[0];
/** A wall 8 m wide, 3 m high and 0.4 m thick, split fine enough to say where it may be climbed. */
function wall(){
  const m=og.procgen.weathering({
    positions:Float32Array.from([-4,0,0, 4,0,0, 4,3,0, -4,3,0, -4,0,-0.4, 4,0,-0.4, 4,3,-0.4, -4,3,-0.4]),
    indices:Uint32Array.of(0,1,2,0,2,3, 5,4,7,5,7,6, 3,2,6,3,6,7, 4,0,3,4,3,7, 1,5,6,1,6,2, 4,5,1,4,1,0),
    step:0.5,years:0,
  });
  if(!m.ok)throw Error(m.reason);
  const {positions,indices}=m.value;
  return {positions,indices};
}
const roots=[{x:-2,y:0,z:0.1},{x:1.5,y:0,z:0.1}];
function grow(desc:Partial<Desc>={}){
  const r=og.procgen.climb({...wall(),roots,seed:3,...desc});
  if(!r.ok)throw Error(r.reason);
  return r.value.plants;
}
const stems=(plants:ReturnType<typeof grow>)=>plants.flatMap(p=>p.branches).flatMap(b=>b.path??[]);

test("stems keep to the wall, reach its top and go over it",()=>{
  const thick=0.012,at=stems(grow({shoot:0,length:8,radius:thick}));
  // How far a place lies off the box, or inside it (below 0).
  const off=(p:{x:number;y:number;z:number})=>{
    const d=[Math.abs(p.x)-4,Math.abs(p.y-1.5)-1.5,Math.abs(p.z+0.2)-0.2];
    return Math.hypot(...d.map(v=>Math.max(v,0)))+Math.min(Math.max(...d),0);
  };
  for(const p of at){expect(off(p)).toBeGreaterThan(-1e-4);expect(off(p)).toBeLessThan(2*thick);}
  expect(at.some(p=>p.y>3&&p.z<-0.1)).toBe(true);
});

test("length, spacing and favour bound where it grows",()=>{
  const short=grow({shoot:0,length:1});
  for(const [i,p] of short.entries())for(const q of stems([p]))
    expect(Math.hypot(q.x-roots[i].x,q.y,q.z)).toBeLessThan(1.1);
  const count=(desc:Partial<Desc>)=>stems(grow({shoot:0,...desc})).length;
  expect(count({spacing:0.1,fork:0.3})).toBeGreaterThan(1.5*count({spacing:0.5,fork:0.3}));
  // Nothing past x = 0, where it would do badly.
  const {positions}=wall(),favour=new Float32Array(positions.length/3).map((_,i)=>positions[3*i]<0.25?1:0);
  const [left,right]=grow({favour,shoot:0});
  expect(Math.max(...stems([left]).map(p=>p.x))).toBeLessThan(0.6);
  expect(right.branches).toEqual([]);
});

test("a plant takes its skeleton and leaves out on the shoots",()=>{
  for(const {branches} of grow({length:3})){
    const plant=og.procgen.plant({branches,leaves:{count:3,size:0.07}});
    if(!plant.ok)throw Error(plant.reason);
    expect(plant.value.branches).toBe(branches.length);
    expect(plant.value.leafCount).toBeGreaterThan(30);
  }
  expect(og.procgen.climb({...wall(),roots,rise:2}).ok).toBe(false);
});
