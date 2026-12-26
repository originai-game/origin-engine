import {beforeAll,expect,test} from "bun:test";
import {og} from "@origingame/engine";
import {loadNativeHost} from "../src/node/index.ts";

beforeAll(()=>{loadNativeHost();});

// A step: a floor at y = 0, a wall up from it at z = 0 and a ledge on top, 6 m wide; they face up and +z.
const step={
  positions:Float32Array.from([-3,0,4, 3,0,4, 3,0,0, -3,0,0, -3,0,0, 3,0,0, 3,2,0, -3,2,0, -3,2,0, 3,2,0, 3,2,-2, -3,2,-2]),
  indices:Uint32Array.from([0,4,8].flatMap(i=>[i,i+1,i+2,i,i+2,i+3])),
};
type Layer=NonNullable<NonNullable<Parameters<typeof og.procgen.dress>[0]>["layers"]>[number];
function put(layer:Layer){
  const r=og.procgen.dress({...step,layers:[{seed:4,radius:0.25,...layer}]});
  if(!r.ok)throw Error(r.reason);
  const {instances,count}=r.value,view=new DataView(instances.buffer,instances.byteOffset);
  return Array.from({length:count},(_,i)=>{
    const [x,y,z]=[0,4,8].map(k=>view.getFloat32(32*i+k,true)),[a,b,c,d]=[12,14,16,18].map(k=>view.getInt16(32*i+k,true)/32767);
    // Its own +y in the mesh's frame.
    return {x,y,z,up:[2*(a*b-c*d),1-2*(a*a+c*c),2*(b*c+a*d)]};
  });
}
const wall=(p:{y:number;z:number})=>Math.abs(p.z)<1e-3&&p.y>1e-3&&p.y<2-1e-3;

test("things stand on the faces that suit them, no nearer than their radius",()=>{
  const all=put({}),flat=put({maxSlope:30}),steep=put({minSlope:60,align:1});
  for(const p of all){
    expect(wall(p)||Math.abs(p.y)<1e-3||Math.abs(p.y-2)<1e-3).toBe(true);
    for(const q of all)if(p!==q)expect(Math.hypot(p.x-q.x,p.y-q.y,p.z-q.z)).toBeGreaterThan(0.25-1e-4);
  }
  // Each kind of face in proportion to its area: 24, 12 and 12 m².
  expect(all.length).toBeGreaterThan(48/0.25**2*0.6);
  expect(all.filter(wall).length/all.length).toBeCloseTo(0.25,1);
  expect(flat.length>0&&!flat.some(wall)).toBe(true);
  expect(steep.length>0&&steep.every(wall)).toBe(true);
  for(const p of steep)expect(p.up[2]).toBeGreaterThan(0.99);
  for(const p of put({minSlope:60,align:0}))expect(p.up[1]).toBeGreaterThan(0.99);
});

test("density thins them out and leaves the rest where they stood",()=>{
  // Full at x = -3, none at x = 3.
  const density=Float32Array.from({length:12},(_,i)=>step.positions[3*i]<0?1:0),some=put({density,radius:0.5});
  const all=new Set(put({radius:0.5}).map(p=>`${p.x},${p.y},${p.z}`));
  expect(some.every(p=>all.has(`${p.x},${p.y},${p.z}`))).toBe(true);
  expect(some.length/all.size).toBeCloseTo(0.5,1);
  expect(some.filter(p=>p.x>2.9).length).toBeLessThan(3);
  expect(put({density:new Float32Array(12).fill(0.25)}).length/put({}).length).toBeCloseTo(0.25,1);
  expect(put({density:new Float32Array(12)})).toEqual([]);
  expect(og.procgen.dress({...step,layers:[{density:new Float32Array(3)}]}).ok).toBe(false);
  expect(og.procgen.dress({...step,layers:[{radius:0.001}]}).ok).toBe(false);
});

test("clusters gather them into patches and leave those within one where they stood",()=>{
  const at=(p:{x:number;y:number;z:number})=>`${p.x},${p.y},${p.z}`;
  const all=put({radius:0.1}),kept=put({radius:0.1,clusterScale:1,clusterThreshold:0.55});
  const every=new Set(all.map(at));
  expect(kept.every(p=>every.has(at(p)))).toBe(true);
  expect(kept.length/all.length).toBeGreaterThan(0.2);
  expect(kept.length/all.length).toBeLessThan(0.6);
  // Thinned evenly to as many, one's neighbours within 0.25 m would fall to the same share.
  const near=(of:typeof all)=>of.reduce((n,p)=>n+of.filter(q=>q!==p&&Math.hypot(p.x-q.x,p.y-q.y,p.z-q.z)<0.25).length,0)/of.length;
  expect(near(kept)/near(all)).toBeGreaterThan(1.4*kept.length/all.length);
  expect(og.procgen.dress({...step,layers:[{clusterThreshold:1.1}]}).ok).toBe(false);
});

test("nothing stands under the ground, under a low roof or inside another block",()=>{
  // A 4 m floor. Over x < 0 a slab 0.5 m up, 0.2 m thick; at x > 1 a block that swallows the floor there, 3 m tall.
  const box=(x0:number,x1:number,y0:number,y1:number)=>{
    const p=(x:number,y:number,z:number)=>[x?x1:x0,y?y1:y0,z?2.5:-2.5];
    return [[0,0,1, 1,0,1, 1,1,1, 0,1,1],[1,0,0, 0,0,0, 0,1,0, 1,1,0],[1,0,1, 1,0,0, 1,1,0, 1,1,1],[0,0,0, 0,0,1, 0,1,1, 0,1,0],[0,1,1, 1,1,1, 1,1,0, 0,1,0],[0,0,0, 1,0,0, 1,0,1, 0,0,1]]
      .flatMap(q=>[0,3,6,9].flatMap(i=>p(q[i],q[i+1],q[i+2])));
  };
  const at=[-2,0,2, 2,0,2, 2,0,-2, -2,0,-2, ...box(-2.5,0,0.5,0.7), ...box(1,2.5,-1,3)];
  const quads=Array.from({length:at.length/12},(_,i)=>4*i);
  const scene={positions:Float32Array.from(at),indices:Uint32Array.from(quads.flatMap(i=>[i,i+1,i+2,i,i+2,i+3]))};
  const floor=(headroom:number,ground:object={})=>{
    const r=og.procgen.dress({...scene,...ground,layers:[{seed:4,radius:0.1,maxSlope:30,headroom}]});
    if(!r.ok)throw Error(r.reason);
    const {instances,count}=r.value,view=new DataView(instances.buffer,instances.byteOffset);
    return Array.from({length:count},(_,i)=>[0,4,8].map(k=>view.getFloat32(32*i+k,true))).filter(p=>Math.abs(p[1])<1e-3);
  };
  const [under,open,inside]=[[-2,0],[0,1],[1,2]].map(([a,b])=>(of:number[][])=>of.filter(p=>p[0]>a&&p[0]<b).length);
  const any=floor(0),low=floor(0.4),tall=floor(0.6);
  expect(under(any)>50&&inside(any)>25).toBe(true);
  // The slab leaves room for the low one; no height is enough inside the block, whose top is 3 m up.
  expect([under(low),open(low),inside(low)]).toEqual([under(any),open(any),0]);
  expect([under(tall),open(tall),inside(tall)]).toEqual([0,open(any),0]);
  // Ground that rises along z from 0.5 m under the floor's zero to 1.5 over it at z = 4; past its edges there is none.
  const ground={columns:2,spacing:{x:4,y:4},heights:Float32Array.from([-0.5,-0.5,1.5,1.5])};
  const kept=floor(0,ground);
  expect(kept).toEqual(any.filter(p=>p[0]<0||p[2]<0||p[2]<=1));
  expect(kept.length).toBeLessThan(any.length);
  expect(og.procgen.dress({...scene,columns:3,heights:new Float32Array(4)}).ok).toBe(false);
  expect(og.procgen.dress({...scene,layers:[{headroom:-1}]}).ok).toBe(false);
});

test("a valley's cliffs, outcrop and slabs go in as they came, and nothing stands inside or close under them",()=>{
  // Ground 12 m square, level but for a scarp of 5 m across the middle, where the outcrop's blocks lie.
  const columns=49,spacing={x:0.25,y:0.25},heights=new Float32Array(columns*columns).map((_,i)=>5*Math.min(1,Math.max(0,(i%columns/4-5)/2)));
  const must=<T,>(r:{ok:true;value:T}|{ok:false;reason:string})=>{if(!r.ok)throw Error(r.reason);return r.value;};
  const outcrop=must(og.procgen.outcrop({columns,heights,spacing,joint:1.5,bed:1,seed:3,variants:4}));
  // One prototype, a slab 2 × 0.2 × 1 m about its middle, laid as kind 7 0.4 m over the ground at x = 2, z = 3, turned a quarter; kind 8 is another's.
  const p=[-1,-0.1,-0.5, 1,-0.1,-0.5, 1,0.1,-0.5, -1,0.1,-0.5, -1,-0.1,0.5, 1,-0.1,0.5, 1,0.1,0.5, -1,0.1,0.5];
  const slab={positions:Float32Array.from(p),colors:new Float32Array(24),uvs:new Float32Array(16),indices:Uint32Array.from([0,1,2]),joins:true};
  const grit={...slab,positions:slab.positions.map(v=>v*0.04)};
  const laid=new Uint8Array(96),v=new DataView(laid.buffer);
  for(const [i,[x,z,kind]] of [[2,3,7],[2,8,8],[2,10,9]].entries()){
    [x!,0.4,z!].forEach((n,k)=>v.setFloat32(32*i+4*k,n,true));
    v.setInt16(32*i+14,Math.round(Math.SQRT1_2*32767),true);v.setInt16(32*i+18,Math.round(Math.SQRT1_2*32767),true);
    for(const k of [20,22,24])v.setUint16(32*i+k,0x3c00,true);
    v.setUint16(32*i+26,kind!,true);
  }
  const strewn=[{instances:laid,meshes:[slab,grit],kinds:Uint32Array.from([7,9])}];
  // A cliff of one shelf 1 m up over x 0 to 4, z 4 to 6: dry along x = 0, half wet or half overgrown, which is enough, along x = 4.
  const shelf=Float32Array.from([0,1,6, 4,1,6, 4,1,4, 0,1,4]),wet=[0,0,0,0, 128,0,0,0, 0,0,0,128, 0,0,0,0];
  const cliff={bed:1,mesh:{positions:shelf,normals:new Float32Array(12),uvs:new Float32Array(8),indices:Uint32Array.from([0,1,2,0,2,3])},aging:{amounts:Uint8Array.from(wet),patch:1,patchiness:0,fade:{r:1,g:1,b:1},stain:{r:1,g:1,b:1},moss:{r:1,g:1,b:1}}};
  const lay=(layer:Layer,more:object={})=>{
    const {instances,count}=must(og.procgen.dress({heights,columns,spacing,layers:[{seed:9,radius:0.15,...layer}],...more})),d=new DataView(instances.buffer,instances.byteOffset);
    return Array.from({length:count},(_,i)=>[0,4,8].map(k=>d.getFloat32(32*i+k,true)));
  };
  const all=lay({on:"ground"}),around=(headroom:number,more:object)=>{
    const kept=new Set(lay({on:"ground",headroom},more).map(String));
    expect(all.filter(q=>kept.has(String(q))).length).toBe(kept.size);
    return all.filter(q=>!kept.has(String(q)));
  };
  // On the ground as it is drawn.
  for(const [x,y] of all)expect(Math.abs(y!-5*Math.min(1,Math.max(0,(x!-5)/2)))).toBeLessThan(1e-3);
  // The slab lies 0.5 m either way along x and 1 along z after its turn, 0.3 m clear of the ground: only what is taller keeps out, and grit and a kind not named keep nothing off.
  const under=(q:number[])=>Math.abs(q[0]!-2)<0.5&&Math.abs(q[2]!-3)<1;
  expect(around(0,{strewn})).toEqual([]);
  expect(around(0.25,{strewn})).toEqual([]);
  expect(around(0.35,{strewn})).toEqual(all.filter(under));
  expect(all.filter(under).length).toBeGreaterThan(40);
  // Inside a block it asks for no headroom to be kept off; what goes is where the outcrop says it covers the ground.
  const lost=around(0,{outcrop}),covered=(q:number[])=>outcrop.covered[Math.round(q[2]!*4)*columns+Math.round(q[0]!*4)]!;
  expect(lost.length).toBeGreaterThan(100);
  expect(lost.every(q=>covered(q)>0)).toBe(true);
  // The shelf roofs the ground under it, and carries plants where it is wet.
  expect(around(1.1,{cliffs:[cliff]})).toEqual(all.filter(q=>q[0]!<4&&q[2]!>4&&q[2]!<6));
  const [any,damp]=[0,1].map(damp=>lay({on:"cliffs",damp},{cliffs:[cliff]}));
  for(const q of any!)expect(Math.abs(q[1]!-1)).toBeLessThan(1e-3);
  expect(damp!.length/any!.length).toBeCloseTo(0.5,1);
  expect(damp!.filter(q=>q[0]!<0.5).length).toBeLessThan(any!.filter(q=>q[0]!<0.5).length/2);
  // Density 0 there clears that part of the ground.
  expect(lay({on:"ground",density:heights.map((_,i)=>i%columns<20?0:1)}).every(q=>q[0]!>=4.75)).toBe(true);
  const refused=(d:object)=>expect(og.procgen.dress(d).ok).toBe(false);
  refused({layers:[{on:"ground"}]});
  refused({heights,columns,spacing,layers:[{}]});
  refused({heights,columns,spacing,layers:[{on:"ground",damp:0.5}]});
  refused({cliffs:[cliff],layers:[{on:"cliffs",density:new Float32Array(4)}]});
});
