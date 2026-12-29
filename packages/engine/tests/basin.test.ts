import { beforeAll, expect, test } from "bun:test";
import { og } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type GameToken } from "../src/runtime.ts";
import { fileURLToPath } from "node:url";
import { cookProject } from "./support/og-bin.ts";
import { channel, columns, rows, size, heights } from "./fixtures/terrain/lib/basin.ts";

beforeAll(() => { loadNativeHost(); });

function must<T>(r: {ok:true; value:T} | {ok:false; reason:string}) {
  if (!r.ok) throw Error(r.reason);
  return r.value;
}

test("a cooked and a runtime channel agree at the same world-space river samples and ledges", () => {
  const root = fileURLToPath(new URL("./fixtures/terrain/", import.meta.url));
  cookProject(root, fileURLToPath(new URL("../../../", import.meta.url)));
  const basin = must(og.procgen.basin(channel, heights));
  const sample = (mode: "cooked" | "runtime" | "bare") => {
    const game = og.game({tick: 60, seed: 1, start(w) {
      const asset = must(og.terrain.load(w, "base/terrain/channel"));
      // River.over_bed samples the collider. Hold the cook's 16-bit bed fixed
      // so this comparison measures the two water and cliff paths alone.
      const grid = must(og.terrain.sampleGrid(w, {
        first: {data: asset.data, x: -64, z: -32}, columns, rows, spacing: {x: 1, y: 1},
      }));
      const info = mode === "cooked" ? asset : must(og.terrain.create(w, {
        columns, rows, size, heights: grid.heights, water: basin.water, cliffs: mode === "bare" ? [] : basin.cliffs,
      }));
      const ground = must(w.spawn({}));
      must(w.insert(ground, og.Terrain, {data: info.data}));
      must(w.insert(ground, og.Collider, {shape: "heightfield", mesh: info.geometry}));
      const water = must(w.spawn({}));
      must(w.insert(water, og.Water, {}));
      must(w.insert(water, og.TerrainWater, {terrain: ground}));
    }});
    const engine = must(createEngine(game as unknown as GameToken, {root}));
    try {
      must(engine.advance(2));
      const w = engine.world;
      const reach = basin.water.rivers.find(r => r.falls.length)!;
      const s = reach.stations;
      const water = [];
      for (let i=0; i<s.length; i+=9) {
        const p = must(og.physics.water(w, {x:s[i]-64, y:s[i+1]-0.05, z:s[i+2]-32}));
        water.push(p && [p.height, p.velocity]);
      }
      expect(water.filter(Boolean).length).toBeGreaterThan(2);
      const ledges = basin.cliffs.map(({mesh}) => {
        const p = mesh.positions;
        const i = 3 * mesh.indices[0];
        return must(og.physics.castRay(w, {
          origin:{x:p[i]-64,y:60,z:p[i+2]-32}, direction:{x:0,y:-1,z:0}, maxDistance:80,
        }))?.distance;
      });
      return {water, ledges};
    } finally { engine.destroy(); }
  };
  const runtime = sample("runtime");
  expect(runtime).toEqual(sample("cooked"));
  const bare = sample("bare");
  expect(runtime.ledges).not.toEqual(bare.ledges);
  expect(runtime.water).not.toEqual(bare.water);
}, 60000);

test("a river is heard where it falls, by the water that goes over", () => {
  const basin = must(og.procgen.basin(channel, heights));
  const game = og.game({tick: 60, seed: 1, start(w) {
    const {data, geometry} = must(og.terrain.create(w, {columns, rows, size, heights, water: basin.water, cliffs: basin.cliffs}));
    const ground = must(w.spawn({}));
    must(w.insert(ground, og.Terrain, {data}));
    must(w.insert(ground, og.Collider, {shape: "heightfield", mesh: geometry}));
    const water = must(w.spawn({}));
    must(w.insert(water, og.Water, {}));
    must(w.insert(water, og.TerrainWater, {terrain: ground}));
  }});
  const engine = must(createEngine(game as unknown as GameToken));
  try {
    must(engine.advance(60));
    const w = engine.world;
    const river = basin.water.rivers.find(r => r.falls.length)!;
    const foot = 9 * (river.falls[0] + 1);
    const at = {x: river.stations[foot] - 64, y: river.stations[foot + 1], z: river.stations[foot + 2] - 32};
    const heard = must(og.physics.breakingWater(w, at, 6))!;
    expect(heard.power).toBeGreaterThan(100);
    expect(Math.hypot(heard.point.x - at.x, heard.point.z - at.z)).toBeLessThan(2);
    // From farther off it is the same water, heard less.
    const off = must(og.physics.breakingWater(w, {...at, y: at.y + 5}, 6))!;
    expect(off.power).toBeLessThan(0.5 * heard.power);
    expect(must(og.physics.breakingWater(w, {...at, y: at.y + 500}, 6))).toBeNull();
    expect(og.physics.breakingWater(w, at, 0).ok).toBe(false);
  } finally { engine.destroy(); }
}, 60000);

test("flow sorts the bar, a plunge clears the pool and wet rock carries attached cover", () => {
  const bed = { columns: 3, size: {x:12, y:8}, heights: new Float32Array(6), seed: 84, cliffs: [] };
  const river = (speed: number) => ({stations:new Float32Array([1,0.2,4,3,0.2,speed,0,1,1, 8,0.2,4,3,0.2,speed,0,1,1]),
    falls:new Uint32Array(), lake:null});
  const read = ({instances,count}: {instances:Uint8Array;count:number}) => Array.from({length:count}, (_, i) => {
    const v = new DataView(instances.buffer, instances.byteOffset+32*i,32);
    return {kind:v.getUint16(26,true), x:v.getFloat32(0,true), y:v.getFloat32(4,true), z:v.getFloat32(8,true)};
  });
  const bar = (speed:number) => read(must(og.procgen.riparian({...bed,rivers:[river(speed)]})));
  const slow=bar(0.1), fast=bar(5);
  expect(slow).toEqual(bar(0.1));
  expect(slow.filter(p=>p.kind===0).length).toBeGreaterThan(fast.filter(p=>p.kind===0).length);
  expect(fast.filter(p=>p.kind===1).length).toBeGreaterThan(slow.filter(p=>p.kind===1).length);
  const fall=river(1);
  fall.stations[1]=10;
  fall.falls=new Uint32Array([0]);
  const pool=read(must(og.procgen.riparian({...bed,rivers:[fall]})));
  expect(pool.some(p=>p.kind===1)).toBe(true);
  expect(pool.every(p=>Math.hypot(p.x-8,p.z-4)>=1.08)).toBe(true);
  const mesh={positions:new Float32Array([1,3,1,1,3,7,11,3,1]), indices:new Uint32Array([0,1,2]),
    normals:new Float32Array([0,1,0,0,1,0,0,1,0]),uvs:new Float32Array(6)};
  const ledge={...bed,rivers:[],cliffs:[{layer:0,bed:1,mesh}]};
  expect(must(og.procgen.riparian(ledge)).count).toBe(0);
  const plants=read(must(og.procgen.riparian({...ledge,seepage:new Float32Array(6).fill(1)})));
  expect(new Set(plants.map(p=>p.kind))).toEqual(new Set([2,3]));
  expect(plants.every(p=>Math.abs(p.y-3)<0.016 && p.x>=1 && p.z>=1 && (p.x-1)/10+(p.z-1)/6<=1.00001)).toBe(true);
  mesh.indices[1]=3;
  expect(og.procgen.riparian(ledge).ok).toBe(false);
  expect(og.procgen.riparian({...bed,rivers:[{...fall,falls:new Uint32Array([1])}]}).ok).toBe(false);
});

test("physical bars grade the toe, displace water and intercept rays without duplicate cover", () => {
  const columns=49, rows=33, size={x:12,y:8};
  const heights=Float32Array.from({length:columns*rows},(_,i)=>Math.abs(Math.floor(i/columns)-16)>6 ? 0.8 : 0);
  const river={stations:Float32Array.from({length:21*9},(_,i)=>[1+Math.floor(i/9)*0.5,0.16,4,3,0.16,4,0,1,1][i%9]),
    falls:new Uint32Array(), lake:null};
  const desc={columns,size,heights,rivers:[river],cliffs:[],seed:84};
  const bed=must(og.procgen.riverbed(desc));
  expect(bed.boulders.length).toBeGreaterThan(0);
  expect(bed.moss.indices.length).toBe(0);
  const section=Array.from({length:17},(_,i)=>bed.heights[(16+i)*columns+24]);
  const flood=section.map((_,i)=>bed.inundation[(16+i)*columns+24]);
  expect(flood[0]).toBe(1);
  expect(flood[16]).toBe(0);
  expect(flood.some(f=>f>0 && f<1)).toBe(true);
  expect(flood.every((f,i)=>!i || f<=flood[i-1])).toBe(true);
  expect(section[0]).toBe(0);
  expect(section[16]).toBe(heights[32*columns+24]);
  expect(section.every((h,i)=>!i || (h>=section[i-1] && h-section[i-1]<0.35))).toBe(true);
  const {instances,count}=bed.placement;
  const view=new DataView(instances.buffer,instances.byteOffset,instances.byteLength);
  expect(count).toBeGreaterThan(0);
  for(let i=0;i<count;i++)expect(view.getUint16(i*32+26,true)).toBe(0);
  const sample=(rocks:boolean)=>{
    const game=og.game({tick:60,seed:1,start(w){
      const info=must(og.terrain.create(w,{columns,rows,size,heights:bed.heights,cliffs:rocks?bed.boulders:[],collision:true,
        water:{size,sea:null,rivers:[river],lakes:[]}}));
      const ground=must(w.spawn({}));
      must(w.insert(ground,og.Terrain,{data:info.data}));
      must(w.insert(ground,og.Collider,{shape:'heightfield',mesh:info.geometry}));
      const water=must(w.spawn({}));
      must(w.insert(water,og.Water,{}));
      must(w.insert(water,og.TerrainWater,{terrain:ground}));
    }});
    const engine=must(createEngine(game as unknown as GameToken));
    try {
      must(engine.advance(2));
      const water=[],rays=[];
      for(let x=-5;x<=5;x+=0.25)for(let z=-1.5;z<=1.5;z+=0.125){
        water.push(must(og.physics.water(engine.world,{x,y:0.08,z})));
        rays.push(must(og.physics.castRay(engine.world,{origin:{x,y:2,z},direction:{x:0,y:-1,z:0},maxDistance:3}))?.distance);
      }
      return {water,rays};
    } finally {engine.destroy();}
  };
  const bare=sample(false), rocks=sample(true);
  expect(rocks.rays.some((r,i)=>r!==undefined && r+0.06<bare.rays[i]!)).toBe(true);
  expect(bare.water.some(Boolean)).toBe(true);
  expect(rocks.water).not.toEqual(bare.water);
},30000);

test("ferns on rock that dips into a river, a lake or the sea all root above its solved water",()=>{
  const size={x:12,y:8}, columns=49, rows=33;
  // The fall at x=4 lands in a pool two metres lower.
  const stations=[[0,3],[2,3],[4,3],[5,1],[8,1],[12,1]].flatMap(([x,level])=>[x,level,4,3,0.6,1,0,1,1]);
  const river={stations:new Float32Array(stations),falls:new Uint32Array([2]),lake:null};
  const heights=Float32Array.from({length:columns*rows},(_,i)=>{
    const x=i%columns/4, z=Math.floor(i/columns)/4, level=x<4.25?3:1;
    return Math.abs(z-4)<1.6 ? level-0.6 : level+0.3;
  });
  // One slab climbs out of the pool, the other comes out over the jet from within it, below the lip's level.
  const slab=(p:number[])=>({layer:0,bed:1,mesh:{positions:new Float32Array(p),normals:new Float32Array(12),
    uvs:new Float32Array(8),indices:new Uint32Array([0,1,2,2,1,3])}});
  const cliffs=[slab([6,0.45,2.6,6,1.8,5.2,10,0.45,2.6,10,1.8,5.2]),slab([4.3,2.6,2.6,4.3,2.6,5.4,5.3,1.7,2.6,5.3,1.7,5.4])];
  const bed={columns,size,heights,cliffs,seepage:new Float32Array(heights.length).fill(1)};
  // The lake covers one corner of the pool's slab: the rock beside it lies as low and stays dry.
  const lake={level:1.4,area:4,depth:1,positions:new Float32Array([6,1.4,2.6,9,1.4,2.6,6,1.4,5.2]),indices:new Uint32Array([0,2,1])};
  type Water={sea:number|null,rivers:typeof river[],lakes:typeof lake[]};
  const none:Water={sea:null,rivers:[],lakes:[]};
  // Open rock holds few ferns: gather those of many seeds.
  const ferns=(water:Water)=>Array.from({length:60},(_,seed)=>seed).flatMap(seed=>{
    const {instances,count}=must(og.procgen.riparian({...bed,seed,...water})), v=new DataView(instances.buffer,instances.byteOffset);
    return Array.from({length:count},(_,i)=>32*i).filter(i=>v.getUint16(i+26,true)===3)
      .map(i=>[0,4,8].map(k=>v.getFloat32(i+k,true)));
  });
  // A river rests at its course's level, falls to the pool's as a thrown body does, and climbs the rock in its
  // way by its velocity head, here at 1 m/s. The solved water stands lower where it runs off
  // past the rock, and no fern is placed by that.
  const course=([x]:number[])=>3-2*Math.min(Math.max(x-4,0),1)**2+1/(2*9.81);
  const dry=ferns(none);
  for(const solved of [{...none,rivers:[river]},{...none,lakes:[lake]},{...none,sea:1.2}]){
    const game=og.game({tick:60,seed:1,start(w){
      // Still air: a breeze ripples the sea.
      must(w.resource(og.Wind)).speed=0;
      const info=must(og.terrain.create(w,{columns,rows,size,heights,cliffs,collision:true,water:{size,...solved}}));
      const ground=must(w.spawn({}));
      must(w.insert(ground,og.Terrain,{data:info.data}));
      must(w.insert(ground,og.Collider,{shape:"heightfield",mesh:info.geometry}));
      const water=must(w.spawn({}));
      must(w.insert(water,og.Water,{}));
      must(w.insert(water,og.TerrainWater,{terrain:ground}));
    }});
    const engine=must(createEngine(game as unknown as GameToken));
    try {
      // Ten seconds, for the pool to have filled and stand still.
      must(engine.advance(600));
      const wet=([x,y,z]:number[])=>{
        const water=must(og.physics.water(engine.world,{x:x-6,y,z:z-4}));
        return water!==null && water.height>y;
      };
      const kept=ferns(solved);
      expect(dry.filter(wet).length).toBeGreaterThan(5);
      expect(kept.filter(wet)).toEqual([]);
      // Drowned sites are dropped where they stand; no other fern moves.
      const under=(p:number[])=>solved.rivers.length ? p[1]!<course(p) : wet(p);
      expect(dry.filter(p=>!under(p))).toEqual(kept);
      if(solved.rivers.length)expect(kept.some(([x,y])=>x>4 && x<5 && y<3)).toBe(true);
      if(solved.lakes.length)expect(kept.some(([x,y])=>x>6 && y<lake.level)).toBe(true);
    } finally { engine.destroy(); }
  }
},30000);

test("ferns gather in the seam at the back of a ledge",()=>{
  const size={x:24,y:8}, columns=25, rows=9, step=0.1, across=200, tread=20, riser=8;
  // A tread two metres deep at y=2 under a riser leaning back into the hill.
  const positions:number[]=[], indices:number[]=[], span=tread+riser+1;
  for(let i=0;i<=across;i++)for(let j=0;j<span;j++){
    const up=Math.max(0,j-tread);
    positions.push(2+i*step,2+up*step,5-Math.min(j,tread)*step-up*step*0.2);
    if(i && j){const a=(i-1)*span+j-1,b=a+span; indices.push(a,b,a+1,a+1,b,b+1);}
  }
  const {instances,count}=must(og.procgen.riparian({columns,size,heights:new Float32Array(columns*rows),rivers:[],seed:84,
    cliffs:[{layer:0,bed:0.5,mesh:{positions:new Float32Array(positions),normals:new Float32Array(positions.length).fill(1),
      uvs:new Float32Array(positions.length/3*2),indices:new Uint32Array(indices)}}],
    seepage:new Float32Array(columns*rows).fill(1)}));
  const v=new DataView(instances.buffer,instances.byteOffset);
  const depth=Array.from({length:count},(_,i)=>32*i).filter(i=>v.getUint16(i+26,true)===3).map(i=>v.getFloat32(i+8,true)-3);
  // An even scatter would leave about a tenth of them in the last 0.2 m.
  expect(depth.length).toBeGreaterThan(10);
  expect(depth.filter(d=>d<0.2).length).toBeGreaterThan(depth.length/2);
});

test("river gravel reserves fern kinds and sorts thin, mostly small fragments by flow",()=>{
  const bed={columns:2,size:{x:10,y:6},heights:new Float32Array(4),seed:14,cliffs:[],gravelVariants:7};
  const sample=(speed:number)=>{
    const river={stations:new Float32Array([0,0.1,3,3,0.1,speed,0,1,1,10,0.1,3,3,0.1,speed,0,1,1]),
      falls:new Uint32Array(),lake:null};
    const {gravel,placement}=must(og.procgen.riverbed({...bed,rivers:[river]}));
    expect(gravel.length).toBe(7);
    for(const m of gravel){
      expect(m.colors.length).toBe(m.positions.length);
      expect(m.uvs.length*3).toBe(m.positions.length*2);
      // Each directed edge has exactly one reverse, even at the end caps.
      const edges=new Set<string>();
      for(let i=0;i<m.indices.length;i+=3){
        const [a,b,c]=m.indices.subarray(i,i+3);
        edges.add(`${a}:${b}`);edges.add(`${b}:${c}`);edges.add(`${c}:${a}`);
      }
      expect(edges.size).toBe(m.indices.length);
      expect(Array.from(edges).every(e=>edges.has(e.split(':').reverse().join(':')))).toBe(true);
    }
    for(const m of gravel) for(let axis=0;axis<3;axis++){
      const p=m.positions.filter((_,i)=>i%3===axis);
      expect(Math.min(...p)).toBeCloseTo(-0.5,5);
      expect(Math.max(...p)).toBeCloseTo(0.5,5);
    }
    const v=new DataView(placement.instances.buffer,placement.instances.byteOffset,placement.instances.byteLength);
    // Instance dimensions here are positive, normal binary16 values.
    const scale=(offset:number)=>{
      const bits=v.getUint16(offset,true);
      return (1+(bits&1023)/1024)*2**((bits>>10)-15);
    };
    const kinds=new Set<number>(), widths=[];
    for(let i=0;i<v.byteLength;i+=32){
      kinds.add(v.getUint16(i+26,true));
      const width=scale(i+20);
      expect(scale(i+22)).toBeLessThan(width*0.53);
      widths.push(width);
    }
    expect(kinds).toEqual(new Set([0,4,5,6,7,8,9]));
    return widths.sort((a,b)=>a-b)[Math.floor(widths.length/2)];
  };
  const slow=sample(0.1);
  expect(slow).toBeLessThan(0.04);
  expect(sample(6)).toBeGreaterThan(slow);
  expect(og.procgen.riverbed({...bed,rivers:[],gravelVariants:33}).ok).toBe(false);
});

test("the same gravel dries progressively above a falling waterline",()=>{
  const sample=(level:number)=>{
    const river={stations:new Float32Array([0,level,2,2,0.2,1,0,1,1,6,level,2,2,0.2,1,0,1,1]),
      falls:new Uint32Array(),lake:null};
    const {placement}=must(og.procgen.riverbed({columns:2,size:{x:6,y:4},heights:new Float32Array(4),seed:33,cliffs:[],rivers:[river]}));
    const data=new DataView(placement.instances.buffer,placement.instances.byteOffset,placement.instances.byteLength);
    return Array.from({length:placement.count},(_,i)=>data.getUint32(i*32+28,true));
  };
  const wet=sample(0.2),damp=sample(-0.06),dry=sample(-0.3);
  expect(wet.length).toBeGreaterThan(0);
  expect(damp.length).toBe(wet.length);
  expect(dry.length).toBe(wet.length);
  expect(wet.every(v=>v===255)).toBe(true);
  expect(damp.every(v=>v>0&&v<255)).toBe(true);
  expect(dry.every(v=>v===0)).toBe(true);
});

test("denser gravel leaves the physical bed and boulders in place",()=>{
  const river={stations:new Float32Array([0,0.1,3,3,0.1,1,0,1,1,10,0.1,3,3,0.1,1,0,1,1]),
    falls:new Uint32Array(),lake:null};
  const bed={columns:2,size:{x:10,y:6},heights:new Float32Array(4),seed:14,cliffs:[],rivers:[river]};
  const coarse=must(og.procgen.riverbed(bed));
  const fine=must(og.procgen.riverbed({...bed,gravelSpacing:0.032}));
  expect(fine.placement.count).toBeGreaterThan(3*coarse.placement.count);
  expect(fine.heights).toEqual(coarse.heights);
  expect(fine.boulders.length).toBeGreaterThan(0);
  expect(fine.boulders).toEqual(coarse.boulders);
  // Each lies past its widest in the bed, which is level here.
  for(const {mesh} of fine.boulders){
    const y=mesh.positions.filter((_,i)=>i%3===1);
    expect(Math.min(...y)+Math.max(...y)).toBeLessThan(0);
  }
  expect(og.procgen.riparian({...bed,gravelSpacing:0}).ok).toBe(false);
});

test("no river boulder shows a gap under it on a rough slope",()=>{
  const columns=41,cell=0.25;
  const heights=Float32Array.from({length:columns*25},(_,i)=>{
    const x=i%columns,z=Math.floor(i/columns);
    return -0.12*x*cell+0.22*Math.abs(z-12)*cell+0.09*Math.sin(x*1.9)*Math.cos(z*1.3);
  });
  const river={stations:new Float32Array([0,0.15,3,2.4,0.2,1,0,1,1, 10,-1.05,3,2.4,0.2,1,0,1,1]),falls:new Uint32Array(),lake:null};
  const bed=must(og.procgen.riverbed({columns,size:{x:10,y:6},heights,seed:14,cliffs:[],rivers:[river]}));
  expect(bed.boulders.length).toBeGreaterThan(10);
  // The highest corner of a cell bounds its ground from above.
  const over=(x:number,z:number)=>{
    const i=Math.min(Math.max(Math.floor(z/cell),0),23)*columns+Math.min(Math.max(Math.floor(x/cell),0),columns-2);
    return Math.max(bed.heights[i]!,bed.heights[i+1]!,bed.heights[i+columns]!,bed.heights[i+columns+1]!);
  };
  for(const {mesh} of bed.boulders){
    const {positions:p,normals:n}=mesh;
    for(let i=0;i<p.length;i+=3)if(n[i+1]!<-0.2)expect(p[i+1]!).toBeLessThan(over(p[i]!,p[i+2]!)+0.001);
  }
});

test("blocks lie along a river's banks, thickest by the water, and none hangs over them",()=>{
  const columns=81,cell=0.25,water=1.2;
  const heights=Float32Array.from({length:columns*49},(_,i)=>{
    const x=i%columns,z=Math.floor(i/columns);
    return -0.05*x*cell+0.4*Math.max(0,Math.abs(z-24)*cell-water)+0.06*Math.sin(x*1.9)*Math.cos(z*1.3);
  });
  const river={stations:new Float32Array([0,0.15,6,2*water,0.2,1,0,1,1, 20,-0.85,6,2*water,0.2,1,0,1,1]),falls:new Uint32Array(),lake:null};
  const desc={columns,size:{x:20,y:12},heights,seed:14,cliffs:[],rivers:[river]};
  const blocks={cover:0.8,width:2.4,size:0.6};
  const {boulders,heights:bed,placement}=must(og.procgen.riverbed({...desc,blocks:{...blocks,splash:0.3}}));
  const plain=must(og.procgen.riverbed(desc));
  expect(placement).toEqual(plain.placement);
  expect(boulders.length).toBeGreaterThan(3*plain.boulders.length);
  expect(boulders.length).toBeGreaterThan(2*must(og.procgen.riverbed({...desc,blocks:{...blocks,cover:0.2}})).boulders.length);
  const over=(x:number,z:number)=>{
    const i=Math.min(Math.max(Math.floor(z/cell),0),47)*columns+Math.min(Math.max(Math.floor(x/cell),0),columns-2);
    return Math.max(bed[i]!,bed[i+1]!,bed[i+columns]!,bed[i+columns+1]!);
  };
  let near=0,far=0;
  for(const {mesh:{positions:p,normals:n}} of boulders){
    let z=0;
    for(let i=0;i<p.length;i+=3){
      z+=p[i+2]!*3/p.length;
      if(n[i+1]!<-0.6)expect(p[i+1]!).toBeLessThan(over(p[i]!,p[i+2]!)+0.001);
    }
    const bank=Math.abs(z-6)-water;
    expect(bank).toBeLessThan(blocks.width+0.2);
    if(bank>0&&bank<0.6)near++;else if(bank>1.8)far++;
  }
  expect(near).toBeGreaterThan(3*far);
  expect(far).toBeGreaterThan(0);
  expect(og.procgen.riparian({...desc,blocks}).ok).toBe(false);
  // The splash wets what is near the water's level, and nothing above its reach.
  let soaked=0;
  for(const {mesh:{positions:p},aging} of boulders)for(let i=0;i<p.length/3;i++){
    const over=p[3*i+1]!-(0.15-0.05*p[3*i]!),wet=aging!.amounts[4*i]!;
    if(over>0.35)expect(wet).toBe(0);
    if(over<0.05){expect(wet).toBe(255);soaked++;}
  }
  expect(soaked).toBeGreaterThan(100);
  expect(must(og.procgen.riverbed({...desc,blocks:{...blocks,splash:0}})).boulders.every(b=>!b.aging)).toBe(true);
  // Moss holds on their tops and not on their sides.
  const {moss,mossColors}=must(og.procgen.riverbed({...desc,blocks,seepage:new Float32Array(heights.length).fill(0.8)}));
  expect(moss.indices.length).toBeGreaterThan(300);
  let area=0,upright=0;
  for(let t=0;t<moss.indices.length;t+=3){
    const [a,b,c]=[0,1,2].map(k=>[0,1,2].map(j=>moss.positions[3*moss.indices[t+k]!+j]!)) as [number[],number[],number[]];
    const u=b.map((v,j)=>v-a[j]!),v=c.map((v,j)=>v-a[j]!);
    const n=[u[1]!*v[2]!-u[2]!*v[1]!,u[2]!*v[0]!-u[0]!*v[2]!,u[0]!*v[1]!-u[1]!*v[0]!],size=Math.hypot(...n)*mossColors[4*moss.indices[t]!+3]!;
    area+=size;if(Math.abs(n[1]!)<0.35*Math.hypot(...n))upright+=size;
  }
  expect(upright).toBeLessThan(0.15*area);
});

test("moss runs on over the edge between two faces of rock",()=>{
  // A block's level top and upright front, four metres long.
  const mesh={positions:new Float32Array([0,1,0, 0,1,1, 4,1,1, 4,1,0, 0,0,1, 4,0,1]),
    normals:new Float32Array(18),uvs:new Float32Array(12),indices:new Uint32Array([0,1,2,0,2,3, 1,4,5,1,5,2])};
  let same=0,mossy=0;
  for(let seed=0;seed<8;seed++){
    const {moss,mossColors}=must(og.procgen.riverbed({columns:2,size:{x:4,y:4},heights:new Float32Array(4).fill(-1),rivers:[],seed,
      cliffs:[{layer:0,bed:1,mesh}],seepage:new Float32Array(4).fill(1),dryingAzimuth:90}));
    const top=new Set<number>(),front=new Set<number>();
    for(let i=0;i<moss.positions.length/3;i++){
      if(mossColors[4*i+3]!<0.05)continue;
      const [x,y,z]=[0,1,2].map(k=>moss.positions[3*i+k]!) as [number,number,number];
      if(z<0.99 && z>0.9)top.add(Math.floor(x*5));
      if(y<0.99 && y>0.9)front.add(Math.floor(x*5));
    }
    for(let x=0;x<20;x++){
      if(top.has(x) || front.has(x))mossy++;
      if(top.has(x) && front.has(x))same++;
    }
  }
  // Neither faces the sun more than the other, so all that parts them is
  // that water lies on the one and drains off the other.
  expect(mossy).toBeGreaterThan(80);
  expect(same/mossy).toBeGreaterThan(0.6);
});

test("moss shares a clipped edge across split UV vertices and vanishes on dry stone",()=>{
  // A narrow seam: both wet corners lie in the same drainage streak.
  const mesh={positions:new Float32Array([0,0,0,0,0,0.02,1,0,0, 1,0,0,0,0,0.02,1,0,0.02]),
    normals:new Float32Array(18),uvs:new Float32Array(12),indices:new Uint32Array([0,1,2,3,4,5])};
  const d={columns:2,size:{x:1,y:1},heights:new Float32Array(4).fill(-1),rivers:[],seed:84,mossFringe:0,cliffs:[{layer:0,bed:1,mesh}]};
  const {moss:wet,mossColors}=must(og.procgen.riverbed({...d,seepage:new Float32Array([1,0,1,0])}));
  const alpha=mossColors.filter((_,i)=>i%4===3);
  expect(mossColors.every(c=>c>=0 && c<=1)).toBe(true);
  const margin=alpha.indexOf(0)*4, body=alpha.indexOf(1)*4;
  expect(mossColors.slice(margin,margin+3)).toEqual(mossColors.slice(body,body+3));
  // The original diagonal x + z / 0.02 = 1 must have one shared cut,
  // regardless of how many additional edges the wet faces subdivide.
  const seam=Array.from(alpha.keys()).filter(i=>alpha[i]===0 &&
    Math.abs(wet.positions[3*i]+wet.positions[3*i+2]/0.02-1)<1e-5);
  expect(seam.length).toBe(1);
  expect(wet.indices.filter(i=>i===seam[0]).length).toBeGreaterThanOrEqual(2);
  expect(alpha.some(a=>a===1)).toBe(true);
  expect(wet.positions.length).toBe(alpha.length*3);
  expect(new Set(wet.indices).size).toBe(alpha.length);
  // On a level slab only raised cushions can tilt the mat's normals. The
  // mat thins out to the stone, so its edge has no rim.
  expect(wet.normals.some((v,i)=>i%3!==1 && Math.abs(v)>0.02)).toBe(true);
  const thick=(from:number,to:number)=>Array.from(alpha.keys()).filter(i=>alpha[i]!>=from && alpha[i]!<=to).map(i=>wet.positions[3*i+1]!);
  expect(Math.max(...thick(0,0.1))).toBeLessThan(0.004);
  expect(Math.max(...thick(1,1))).toBeGreaterThan(0.012);
  expect(must(og.procgen.riverbed({...d,seepage:new Float32Array(4)})).moss.indices.length).toBe(0);
  mesh.indices[4]=6;
  expect(og.procgen.riverbed(d).ok).toBe(false);
});

test("moss thins out on both sides of where its mat would end",()=>{
  // A level slab, wet all over.
  const mesh={positions:new Float32Array([0,0,0,0,0,3,3,0,3,3,0,0]),
    normals:new Float32Array(12),uvs:new Float32Array(8),indices:new Uint32Array([0,1,2,0,2,3])};
  const spread=(mossFringe:number)=>{
    const {moss,mossColors}=must(og.procgen.riverbed({columns:2,size:{x:3,y:3},heights:new Float32Array(4).fill(-1),rivers:[],seed:5,mossFringe,
      seepage:new Float32Array(4).fill(0.5),cliffs:[{layer:0,bed:1,mesh}]}));
    let reach=0,closed=0;
    for(let i=0;i<moss.indices.length;i+=3){
      const [a,b,c]=[0,1,2].map(k=>moss.indices[i+k]!) as [number,number,number],p=moss.positions;
      const area=Math.abs((p[3*b]!-p[3*a]!)*(p[3*c+2]!-p[3*a+2]!)-(p[3*b+2]!-p[3*a+2]!)*(p[3*c]!-p[3*a]!))/2;
      reach+=area;
      if([a,b,c].every(k=>mossColors[4*k+3]===1))closed+=area;
    }
    return {reach,closed};
  };
  const line=spread(0),fringe=spread(0.2);
  expect(line.closed).toBeGreaterThan(0.6*line.reach);
  expect(fringe.reach).toBeGreaterThan(1.1*line.reach);
  expect(fringe.closed).toBeLessThan(0.8*line.closed);
  // Closed, it has no hole at the alphaTest its colours are made for.
  const {albedo}=must(og.procgen.surface({pattern:"moss",side:256,seed:5}));
  expect(albedo.every((v,i)=>i%4!==3||v/255>0.15)).toBe(true);
});

test("shoots stand on closed moss at the density asked for, upright on its faces",()=>{
  // A slab leaning 45 degrees, wet all over.
  const mesh={positions:new Float32Array([0,0,0,0,0,3,3,3,3,3,3,0]),
    normals:new Float32Array([0,1,2,3].flatMap(()=>[-Math.SQRT1_2,Math.SQRT1_2,0])),uvs:new Float32Array(8),indices:new Uint32Array([0,1,2,0,2,3])};
  const grow=(mossShoots?:number)=>must(og.procgen.riverbed({columns:2,size:{x:3,y:3},heights:new Float32Array(4).fill(-1),rivers:[],seed:5,
    ...(mossShoots===undefined?{}:{mossShoots}),seepage:new Float32Array(4).fill(1),cliffs:[{layer:0,bed:1,mesh}]}));
  expect(grow().mossShoots.count).toBe(0);
  const {moss:{positions:p,indices},mossColors,mossShoots:{instances,count}}=grow(400);
  // The mat's area, all of it and where it has closed.
  let all=0,closed=0;
  for(let i=0;i<indices.length;i+=3){
    const [a,b,c]=[0,1,2].map(k=>indices[i+k]!) as [number,number,number];
    const e=(i:number)=>[0,1,2].map(k=>p[3*i+k]!-p[3*a+k]!) as [number,number,number],[u,v]=[e(b),e(c)];
    const area=Math.hypot(u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0])/2;
    all+=area;
    if([a,b,c].every(k=>mossColors[4*k+3]===1))closed+=area;
  }
  expect(closed).toBeGreaterThan(1);
  expect(count).toBeGreaterThan(0.9*400*closed);
  expect(count).toBeLessThan(1.1*400*all);
  const view=new DataView(instances.buffer,instances.byteOffset);
  let lean=0;
  for(let i=0;i<count;i++){
    const [x,y]=[view.getFloat32(32*i,true),view.getFloat32(32*i+4,true)];
    // On the mat, which rises at most some 7 cm off the slab.
    expect((y-x)*Math.SQRT1_2).toBeGreaterThan(-0.01);
    expect((y-x)*Math.SQRT1_2).toBeLessThan(0.09);
    const [qx,qz]=[view.getInt16(32*i+12,true)/32767,view.getInt16(32*i+16,true)/32767];
    lean+=1-2*(qx*qx+qz*qz);
  }
  expect(lean/count).toBeGreaterThan(0.6);
  expect(lean/count).toBeLessThan(0.8);
  expect(grow(400).mossShoots.instances).toEqual(instances);
});

test("moss on slivers of rock at the edge of the wet comes to an end",()=>{
  // Three faces some centimetres wide and two metres long, from a headwall.
  const mesh={positions:new Float32Array([39.740513,10.303509,27.200155, 39.893856,10.264262,26.852314,
      39.230274,8.098653,26.105305, 39.920883,10.265708,26.800343, 39.271706,8.12339,26.041058]),
    normals:new Float32Array(15),uvs:new Float32Array(10),indices:new Uint32Array([0,1,2, 1,3,4, 1,4,2])};
  const columns=257;
  const seepage=Float32Array.from({length:columns*columns},(_,i)=>i%columns<=158 ? 0.01 : 0);
  const r=og.procgen.riverbed({columns,size:{x:64,y:64},heights:new Float32Array(columns*columns).fill(9.4),
    rivers:[],seed:513,seepage,cliffs:[{layer:0,bed:1,mesh}]});
  expect(r.ok).toBe(true);
});

test("a wet wall retains more moss facing away from sun and repeats by seed",()=>{
  const mesh={positions:new Float32Array([0,0,0,1,0,0,0,1,0,1,1,0]),
    normals:new Float32Array(12),uvs:new Float32Array(8),indices:new Uint32Array([0,1,2,2,1,3])};
  const d={columns:2,size:{x:1,y:1},heights:new Float32Array(4).fill(-1),rivers:[],
    seepage:new Float32Array(4).fill(1),cliffs:[{layer:0,bed:1,mesh}]};
  const wall=(dryingAzimuth:number,seed=84)=>must(og.procgen.riverbed({...d,dryingAzimuth,seed}));
  const shade=wall(180);
  expect(shade.moss.indices.length).toBeGreaterThan(wall(0).moss.indices.length);
  expect(shade.moss).toEqual(wall(180).moss);
  expect(shade.moss.positions).not.toEqual(wall(180,85).moss.positions);
});

test("jointed beds cross a signed scarp in metres; seepage changes only material kinds", () => {
  const desc = { columns: 3, spacing: { x: 2, y: 3 }, heights: new Float32Array([-2,-2,4,-2,-2,4]),
    joint: 1, bed: 2, variants: 5, seed: 33 };
  const dry = must(og.procgen.outcrop(desc)).placement;
  const wet = must(og.procgen.outcrop({ ...desc, seepage: new Float32Array(6).fill(1) })).placement;
  expect(dry.count).toBe(6);
  expect(wet.count).toBe(dry.count);
  const points = new Set<string>();
  for (let i = 0; i < dry.count; i++) {
    const block = (bytes: Uint8Array) => new DataView(bytes.buffer, bytes.byteOffset + i * 32, 32);
    const a = block(dry.instances), b = block(wet.instances);
    const bed = a.getInt32(28, true), z = a.getFloat32(8, true);
    expect(a.getFloat32(0, true)).toBeCloseTo(2 + (bed + 1) * 2 / 3, 5);
    points.add(`${bed}/${z}`);
    expect(b.getUint16(26, true)).toBe(a.getUint16(26, true) + 5);
    expect(wet.instances.slice(32*i, 32*i+26)).toEqual(dry.instances.slice(32*i, 32*i+26));
  }
  expect(points).toEqual(new Set(["-1/0", "0/0", "1/0", "-1/3", "0/3", "1/3"]));
  expect(must(og.procgen.outcrop({ ...desc, slope: 80 })).placement.count).toBe(0);
  expect(og.procgen.outcrop({ ...desc, seepage: new Float32Array(5) }).ok).toBe(false);
  expect(og.procgen.outcrop({ ...desc, bed: 0 }).ok).toBe(false);
});

test("an outcrop stands out of loose ground alone, its other blocks as they were", () => {
  const columns = 41, heights = new Float32Array(columns * columns).map((_, i) => i % columns * 2);
  const laid = (share?: (x: number) => number) => {
    const { instances, count } = must(og.procgen.outcrop({ columns, heights, seed: 5,
      ...(share ? { buried: heights.map((_, i) => share(i % columns)) } : {}) })).placement;
    return Array.from({ length: count }, (_, i) => instances.slice(32 * i, 32 * i + 32).join());
  };
  const bare = laid();
  expect(laid(() => 0)).toEqual(bare);
  expect(laid(() => 1)).toEqual([]);
  // Half the slope under scree, and all of it half buried.
  const foot = laid(x => x < 20 ? 1 : 0), thin = laid(() => 0.5), all = new Set(bare);
  for (const some of [foot, thin]) {
    expect(some.every(block => all.has(block))).toBe(true);
    expect(some.length / bare.length).toBeGreaterThan(0.4);
    expect(some.length / bare.length).toBeLessThan(0.6);
  }
  expect(og.procgen.outcrop({ columns, heights, buried: new Float32Array(5) }).ok).toBe(false);
});

test("no block of an outcrop reaches into a river, and the rest stay as they were", () => {
  const columns = 41, joint = 3, heights = new Float32Array(columns * columns).map((_, i) => i % columns * 2);
  // Across the slope and down it, 2 m wide, with a bend between: x, level, z, width, depth, speed, foam, bank, flow.
  const course = [[4, 0], [18, 17], [36, 21]], width = 2;
  const river = { stations: Float32Array.from(course.flatMap(([x, z]) => [x, 0, z, width, 0.5, 1, 0, 0, 1])), falls: new Uint32Array(), lake: null };
  const laid = (rivers: typeof river[]) => {
    const { placement: { instances, count }, sizes } = must(og.procgen.outcrop({ columns, heights, joint, seed: 5, variants: 7, rivers }));
    const v = new DataView(instances.buffer, instances.byteOffset);
    const half = (o: number) => { const b = v.getUint16(o, true); return (1 + (b & 1023) / 1024) * 2 ** ((b >> 10) - 15); };
    return Array.from({ length: count }, (_, i) => {
      const o = 32 * i, kind = v.getUint16(o + 26, true), turn = 2 * Math.atan2(v.getInt16(o + 14, true), v.getInt16(o + 18, true));
      const wide = sizes[3 * kind]! * half(o + 20), deep = sizes[3 * kind + 2]! * half(o + 24);
      // How near the course any of its ground plan comes, sampled.
      let near = Infinity;
      for (let j = 0; j <= 8; j++) for (let k = 0; k <= 8; k++) {
        const x = (j / 8 - 0.5) * wide, z = (k / 8 - 0.5) * deep;
        const px = v.getFloat32(o, true) + x * Math.cos(turn) + z * Math.sin(turn), pz = v.getFloat32(o + 8, true) - x * Math.sin(turn) + z * Math.cos(turn);
        for (let n = 0; n + 1 < course.length; n++) {
          const [ax, az] = course[n]!, dx = course[n + 1]![0]! - ax!, dz = course[n + 1]![1]! - az!;
          const t = Math.max(0, Math.min(1, ((px - ax!) * dx + (pz - az!) * dz) / (dx * dx + dz * dz)));
          near = Math.min(near, Math.hypot(px - ax! - t * dx, pz - az! - t * dz));
        }
      }
      return { near, bytes: instances.slice(o, o + 32).join() };
    });
  };
  const all = laid([]), clear = laid([river]), left = new Set(clear.map(b => b.bytes));
  expect(clear.every(b => b.near > width / 2 - 0.03)).toBe(true);
  // Only those in its way are gone.
  const gone = all.filter(b => !left.has(b.bytes));
  expect(gone.length).toBeGreaterThan(20);
  expect(gone.every(b => b.near < width / 2 + 0.3)).toBe(true);
  expect(gone.length + clear.length).toBe(all.length);
  expect(og.procgen.outcrop({ columns, heights, rivers: [{ ...river, stations: new Float32Array(9) }] }).ok).toBe(false);
});

test("an outcrop marks the ground under its blocks, and a mask of it keeps plants out of them",()=>{
  // Taller than wide and sparse, on a grid of unlike spacings, so rows and columns or a turn the wrong way would show.
  const columns=61,rows=31,spacing={x:0.5,y:0.8},heights=new Float32Array(columns*rows).map((_,i)=>i%columns*0.6+Math.floor(i/columns)*0.3);
  const {placement:{instances,count},sizes,covered}=must(og.procgen.outcrop({columns,heights,spacing,joint:3,bed:4,seed:5,variants:7}));
  const v=new DataView(instances.buffer,instances.byteOffset),half=(o:number)=>{const b=v.getUint16(o,true);return (1+(b&1023)/1024)*2**((b>>10)-15);};
  // How far a place on the ground is from the nearest block's plan, 0 inside it.
  const out=(px:number,pz:number)=>{
    let near=Infinity;
    for(let o=0;o<32*count;o+=32){
      const k=3*v.getUint16(o+26,true),turn=2*Math.atan2(v.getInt16(o+14,true),v.getInt16(o+18,true)),dx=px-v.getFloat32(o,true),dz=pz-v.getFloat32(o+8,true);
      const x=dx*Math.cos(turn)-dz*Math.sin(turn),z=dx*Math.sin(turn)+dz*Math.cos(turn);
      near=Math.min(near,Math.hypot(Math.max(0,Math.abs(x)-sizes[k]!*half(o+20)/2),Math.max(0,Math.abs(z)-sizes[k+2]!*half(o+24)/2)));
    }
    return near;
  };
  expect(covered.length).toBe(heights.length);
  covered.forEach((c,i)=>expect(Math.abs(c-Math.max(0,1-out(i%columns*spacing.x,Math.floor(i/columns)*spacing.y)/0.8))).toBeLessThan(0.02));
  const inside=(exclude:NonNullable<NonNullable<NonNullable<Parameters<typeof og.procgen.place>[0]>["layers"]>[number]["exclude"]>)=>{
    const {instances:b,count:n}=must(og.procgen.place({columns,rows,spacingX:spacing.x,spacingZ:spacing.y,heights,fields:covered,layers:[{radius:0.3,seed:3,exclude}]})),d=new DataView(b.buffer,b.byteOffset);
    return Array.from({length:n},(_,i)=>out(d.getFloat32(32*i,true),d.getFloat32(32*i+8,true))).filter(o=>o===0).length/n;
  };
  expect(inside([])).toBeGreaterThan(0.2);
  expect(inside([{kind:"mask",field:0,threshold:0.5}])).toBeLessThan(0.01);
});

test("an outcrop's prototypes come in the sizes its blocks have, so none stretches its texture far",()=>{
  const columns=41, joint=1.5, bed=0.5, variants=7, heights=new Float32Array(columns*columns).map((_,i)=>i%columns*2);
  const {placement:{instances,count},sizes}=must(og.procgen.outcrop({columns,heights,joint,bed,variants,seed:5}));
  expect(sizes.length).toBe(3*variants);
  expect(count).toBeGreaterThan(500);
  const v=new DataView(instances.buffer,instances.byteOffset), used=new Set<number>();
  // A block is 1.08 to 1.86 joints wide, 1.18 to 1.83 beds high and 0.66 to 1.38 joints deep.
  const least=[1.08*joint,1.18*bed,0.66*joint], most=[1.86*joint,1.83*bed,1.38*joint];
  for(let i=0;i<count;i++){
    const kind=v.getUint16(32*i+26,true); used.add(kind);
    for(let a=0;a<3;a++){
      const half=v.getUint16(32*i+20+2*a,true), scale=(1+(half&1023)/1024)*2**((half>>10)-15), size=scale*sizes[3*kind+a];
      expect(size).toBeGreaterThan(least[a]-0.01);
      expect(size).toBeLessThan(most[a]+0.01);
      expect(Math.max(scale,1/scale)).toBeLessThan(1.5);
    }
  }
  expect(used.size).toBe(variants);
});

test("a basin keeps cut ground, channel stations, fall landings and shores in the same frame", () => {
  const desc = { columns, rows, size, stages: [{ kind: "water", source: 480, minLength: 4, width: 1.8, rock: 3 }] } as const;
  const b = must(og.procgen.basin(desc, heights));
  expect(b.terrain).toEqual(must(og.procgen.heightmap(desc, heights)));
  expect(b.shore?.length).toBe(columns * rows);
  expect(b.shore!.some(x => x === 0)).toBe(true);
  expect(b.cliffs.some(c => c.layer === 3 && c.mesh.indices.length > 0)).toBe(true);
  expect(b.water.rivers.some(r => r.falls.length > 0)).toBe(true);
  for (const r of b.water.rivers) {
    const p = r.stations;
    expect(p.length % 9).toBe(0);
    expect(p.every(Number.isFinite)).toBe(true);
    const flows = Array.from(p).filter((_, i) => i % 9 === 8);
    expect(flows).toEqual([...flows].sort((a, b) => a - b));
    // A full channel at 1 m/s where 480 m2 drain to it, and no more than all the ground gives.
    const source = 1.8 * 0.5 * 2 / 3;
    expect(flows[0]).toBeGreaterThanOrEqual(source * 0.999);
    expect(flows.at(-1)!).toBeLessThanOrEqual(source * size.x * size.y / 480);
    for (const index of r.falls) {
      const i = index * 9;
      expect(p[i+1] - p[i+10]).toBeGreaterThanOrEqual(Math.hypot(p[i] - p[i+9], p[i+2] - p[i+11]) - 0.0001);
    }
  }
});

test("the ground stays behind the rock of a fall's banks", () => {
  const b = must(og.procgen.basin({ columns, rows, size, stages: [{ kind: "water", source: 480, minLength: 4, width: 1.8, rock: 3 }] }, heights));
  const cell = [size.x / (columns - 1), size.y / (rows - 1)], h = b.terrain.heights;
  const ground = (x: number, z: number) => {
    const [u, v] = [x / cell[0], z / cell[1]], [c, r] = [Math.floor(u), Math.floor(v)], i = r * columns + c, [s, t] = [u - c, v - r];
    return (h[i] * (1 - s) + h[i+1] * s) * (1 - t) + (h[i+columns] * (1 - s) + h[i+columns+1] * s) * t;
  };
  let rock = 0, buried = 0;
  for (const { stations: p, falls } of b.water.rivers) for (const f of falls) {
    const [a, c] = [p.subarray(9 * f, 9 * f + 9), p.subarray(9 * f + 9, 9 * f + 18)];
    for (const { mesh: { positions: q, indices, uvs } } of b.cliffs) for (let k = 0; k < indices.length; k += 3) {
      const i = 3 * indices[k], j = 3 * indices[k+1], l = 3 * indices[k+2];
      const at = [(q[i] + q[j] + q[l]) / 3, (q[i+1] + q[j+1] + q[l+1]) / 3, (q[i+2] + q[j+2] + q[l+2]) / 3];
      if (Math.hypot(at[0] - a[0], at[2] - a[2]) > 4) continue;
      const e = [0, 1, 2].map(n => q[j+n] - q[i+n]), g = [0, 1, 2].map(n => q[l+n] - q[i+n]);
      const n = [e[1]*g[2] - e[2]*g[1], e[2]*g[0] - e[0]*g[2], e[0]*g[1] - e[1]*g[0]], area = Math.hypot(...n);
      const run = Math.hypot(c[0] - a[0], c[2] - a[2]);
      const across = Math.abs((at[0] - a[0]) * (c[2] - a[2]) - (at[2] - a[2]) * (c[0] - a[0])) / run;
      // The texture of a face stands at its height; behind the crest it runs on, over rock that ends in the hill.
      if ((uvs[2*i/3+1] + uvs[2*j/3+1] + uvs[2*l/3+1]) / 3 > at[1] + 0.3) continue;
      // Upright rock of the banks beside the fall, in the upper half of its drop.
      if (across < a[3] / 2 + 0.1 || Math.abs(n[1]) > 0.3 * area || at[1] < (a[1] + c[1]) / 2 || at[1] > a[1]) continue;
      rock += area;
      if (ground(at[0] + 0.02 * n[0] / area, at[2] + 0.02 * n[2] / area) > at[1]) buried += area;
    }
  }
  expect(rock).toBeGreaterThan(5);
  // All but what touches the river's bed above the lip, which stays as it was cut.
  expect(buried / rock).toBeLessThan(0.03);
});

test("a fall's wall has an apron on its banks, and none in its river", () => {
  const made = (talus: number) => must(og.procgen.basin({ columns, rows, size, stages: [
    { kind: "water", source: 480, minLength: 4, width: 1.8, rock: 3 },
    // No scarp is this high, so all the talus is the falls'.
    { kind: "cliffs", height: 1000, layer: 2, talus },
  ] }, heights));
  const b = made(0.6), area = (a: Float32Array) => a.filter(v => v > 0.5).length;
  expect(b.terrain.heights).toEqual(made(0.1).terrain.heights);
  expect(area(b.apron!)).toBeGreaterThan(5);
  expect(area(b.apron!)).toBeGreaterThan(area(made(0.2).apron!));
  expect(area(made(0).apron!)).toBe(0);
  const falls = b.water.rivers.flatMap(({ stations: p, falls }) => [...falls].map(f => [p[9 * f]!, p[9 * f + 2]!]));
  for (const [i, v] of b.apron!.entries()) {
    if (v === 0) continue;
    expect(b.shore![i]!).toBeGreaterThan(0);
    const [x, z] = [i % columns * size.x / (columns - 1), Math.floor(i / columns) * size.y / (rows - 1)];
    expect(Math.min(...falls.map(([a, c]) => Math.hypot(x - a!, z - c!)))).toBeLessThan(25);
  }
});

test("bedded faces keep their layer, indexed normals and UVs separate from the heightfield", () => {
  const b = must(og.procgen.basin({ columns, rows, size, strata: { thickness: 1.6, dip: 9 }, stages: [
    { kind: "thermal", iterations: 2 },
    { kind: "cliffs", slope: 42, height: 3, layer: 2 },
  ] }, heights));
  expect(b.scree?.length).toBe(heights.length);
  // An apron lies at the cliffs' feet alone, and there is none without them.
  expect(b.apron!.length).toBe(heights.length);
  const share = b.apron!.filter(v => v > 0).length / heights.length;
  expect(share).toBeGreaterThan(0.005);
  expect(share).toBeLessThan(0.6);
  expect(b.apron!.every(v => v >= 0 && v <= 1)).toBe(true);
  expect(must(og.procgen.basin({ columns, rows, size, stages: [{ kind: "thermal", iterations: 2 }] }, heights)).apron).toBeNull();
  expect(b.cliffs.length).toBeGreaterThan(0);
  for (const {layer, bed, mesh} of b.cliffs) {
    // What has no beds is the hill's own ground behind a crest.
    expect(layer).toBe(bed > 0 ? 2 : null);
    expect(mesh.indices.every(i => 3*i < mesh.positions.length)).toBe(true);
    expect(mesh.normals.length).toBe(mesh.positions.length);
    expect(mesh.uvs.length*3).toBe(mesh.positions.length*2);
  }
  expect(b.water).toEqual({ size, sea: null, rivers: [], lakes: [] });
  expect(b.shore).toBeNull();
  expect(og.procgen.basin({ columns, rows, size }, heights.subarray(1)).ok).toBe(false);
});

test("a cliff ages only where its stage says, by what its climate gives it", () => {
  const faces = (weathering?: object) =>
    must(og.procgen.basin({ columns, rows, size, stages: [{ kind: "cliffs", slope: 42, height: 3, ...(weathering && { weathering }) }] }, heights)).cliffs.filter(c => c.bed > 0);
  const plain = faces();
  expect(plain.length).toBeGreaterThan(0);
  expect(plain.every(c => c.aging === undefined)).toBe(true);
  // The most each change (wet, stained, bleached, overgrown) reaches anywhere.
  const most = (weathering: object) => {
    const top = [0, 0, 0, 0];
    faces(weathering).forEach(({ mesh, aging }, i) => {
      expect(mesh.positions).toEqual(plain[i].mesh.positions);
      expect(aging!.amounts.length).toBe(mesh.positions.length / 3 * 4);
      aging!.amounts.forEach((v, k) => { top[k % 4] = Math.max(top[k % 4], v); });
    });
    return top;
  };
  const [wet, stained, bleached] = most({ years: 80, rain: 0, seep: 1 });
  expect(wet).toBeGreaterThan(100);
  expect(stained).toBeGreaterThan(20);
  expect(bleached).toBeGreaterThan(20);
  const dry = most({ years: 80, rain: 0, seep: 0 });
  expect([dry[0], dry[1]]).toEqual([0, 0]);
  expect(most({ years: 80, seep: 0, fadeYears: 0, stainYears: 0, mossYears: 0 })).toEqual([0, 0, 0, 0]);
  expect(og.procgen.basin({ columns, rows, size, stages: [{ kind: "cliffs", weathering: { seep: 2 } }] }, heights).ok).toBe(false);
});

test("each bed of a cliff is of one of its rocks, wherever its dip takes it", () => {
  const [red, blue] = [{ color: { r: 1, g: 0, b: 0 }, share: 2 }, { color: { r: 0, g: 0, b: 1 } }];
  const faces = (rocks?: object[]) => og.procgen.basin({ columns, rows, size, strata: { thickness: 1.6, dip: 12, azimuth: 90 },
    stages: [{ kind: "cliffs", slope: 42, height: 3, disorder: 0, ...(rocks && { rocks }) }] }, heights);
  const rock = (rocks?: object[]) => must(faces(rocks)).cliffs.filter(c => c.bed > 0);
  const plain = rock(), tinted = rock([red, blue]);
  expect(plain.every(c => c.tint === undefined)).toBe(true);
  // How far the rock is one at one height, in the pile and in the world.
  const alike = (height: (c: typeof plain[number], i: number) => number) => {
    const at = new Map<number, [number, number]>();
    for (const c of tinted) for (let i = 0; i < c.tint!.length / 3; i++) {
      const key = Math.floor(height(c, i) / 0.1), n = at.get(key) ?? [0, 0];
      n[c.tint![3 * i]! > 0 ? 0 : 1]++;
      at.set(key, n);
    }
    const all = [...at.values()];
    return all.reduce((s, n) => s + Math.max(...n), 0) / all.reduce((s, n) => s + n[0] + n[1], 0);
  };
  let [reds, all] = [0, 0];
  tinted.forEach(({ mesh, tint }, i) => {
    expect(mesh).toEqual(plain[i]!.mesh);
    expect(tint!.length).toBe(mesh.positions.length);
    for (let k = 0; k < tint!.length; k += 3) {
      // Never between the two.
      expect([tint![k]! > 0, tint![k + 1], tint![k + 2] === 0]).toEqual([tint![k]! > 0, 0, tint![k]! > 0]);
      reds += +(tint![k]! > 0); all++;
    }
  });
  expect(reds / all).toBeGreaterThan(0.4);
  expect(reds / all).toBeLessThan(0.9);
  const [pile, level] = [alike((c, i) => c.mesh.uvs[2 * i + 1]!), alike((c, i) => c.mesh.positions[3 * i + 1]!)];
  expect(pile).toBeGreaterThan(0.85);
  expect(pile).toBeGreaterThan(level + 0.05);
  expect(rock([red, { ...blue, share: 0 }]).every(c => c.tint!.every((v, i) => (v > 0) === (i % 3 === 0)))).toBe(true);
  for (const rocks of [[], [{ share: 0 }], [{ color: { r: 2.5, g: 1, b: 1 } }]]) expect(faces(rocks).ok).toBe(false);
});

test("runtime terrain accepts basin water and rejects partial reaches and invalid lake triangles", () => {
  const bowl = heights.map((_, i) => Math.min(10, Math.hypot(i % columns - 43, Math.floor(i / columns) - 24) / 2));
  const desc = {columns, rows, size, stages: [{kind: "water", source: 480, minLength: 4, rock: 0}]} as const;
  const lake = must(og.procgen.basin(desc, bowl));
  const river = must(og.procgen.basin(desc, heights));
  expect(lake.water.lakes.length).toBeGreaterThan(0);
  expect(river.water.rivers.length).toBeGreaterThan(0);
  const engine = must(createEngine(og.game({ tick: 60, seed: 1, start() {} }) as unknown as GameToken));
  try {
    og.runAssets(engine.world, w => {
      for (const {water, terrain, cliffs} of [lake, river]) {
        const info = must(og.terrain.create(w, {columns, rows, size, heights: terrain.heights, water, cliffs}));
        expect(info.rivers).toBe(water.rivers.length);
        expect(info.lakes).toBe(water.lakes.length);
        expect(info.seaLevel).toBeNull();
      }
      const r = river.water.rivers[0];
      const l = lake.water.lakes[0];
      const create = (water: typeof lake.water) => og.terrain.create(w, {columns, rows, size, heights, water});
      const coast = must(og.procgen.basin({columns, rows, size, sea: 0}, heights));
      expect(must(create(coast.water)).seaLevel).toBe(0);
      expect(must(create({...coast.water, sea: -2.5})).seaLevel).toBe(-2.5);
      expect(must(og.terrain.create(w, {columns, rows, size, heights})).seaLevel).toBe(0);
      expect(create({...river.water,size:{x:64,y:128}}).ok).toBe(false);
      expect(create({...river.water, rivers: [{...r, stations: r.stations.subarray(1)}]}).ok).toBe(false);
      expect(create({...lake.water, lakes: [{...l, indices: new Uint32Array([0, 1, l.positions.length / 3])}]}).ok).toBe(false);
      expect(must(create({...lake.water, lakes: [{...l, depth: 0}]})).lakes).toBe(1);
      const c = river.cliffs[0];
      expect(og.terrain.create(w, {columns, rows, size, heights, cliffs:[{...c,mesh:{...c.mesh,normals:c.mesh.normals.subarray(1)}}]}).ok).toBe(false);
      const white = {r:1,g:1,b:1};
      const aging = {amounts:new Uint8Array(c.mesh.positions.length/3*4),patch:1,patchiness:0.5,fade:white,stain:white,moss:white};
      const aged = (a: object) => og.terrain.create(w, {columns, rows, size, heights, cliffs:[{...c,aging:{...aging,...a}}]}).ok;
      expect(aged({})).toBe(true);
      expect(aged({amounts:aging.amounts.subarray(1)})).toBe(false);
      expect(aged({patch:0})).toBe(false);
      expect(aged({patchiness:1.5})).toBe(false);
      expect(og.terrain.create(w, {columns, rows, size, heights, cliffs:[{...c,tint:new Uint8Array(3)}]}).ok).toBe(false);
    });
  } finally {
    engine.destroy();
  }
});

test("material rules lay snow on a cliff's level top and none on its face",()=>{
  // Long enough that its middle stands clear of the ends, which come down to the slope.
  const columns=65,rows=65,size={x:32,y:32};
  const heights=new Float32Array(columns*rows).map((_,i)=>20-9*Math.min(1,Math.max(0,(i%columns/2-14)/3)));
  const build=(layer?:number)=>must(og.procgen.basin({columns,rows,size,seed:8,stages:[
    {kind:"cliffs",slope:50,height:4,step:0.5,bed:0.8,joint:1.2,relief:0.5,talus:0,...(layer===undefined?{}:{layer})},
    {kind:"materials",rules:[
      {layer:0,bands:[{input:"slope",min:40}]},
      {layer:1,bands:[{input:"slope",max:40}]},
    ]},
  ]},heights));
  const snow=(b:ReturnType<typeof build>,low:number,high:number)=>{
    let on=0,all=0;
    for(const {mesh:{positions:p,normals:n}} of b.cliffs)for(let i=0;i<p.length;i+=3){
      // Steeper than the rule's 40 degrees: a lost block's level top does hold snow.
      if(p[i+1]<low||p[i+1]>high||p[i+2]<12||p[i+2]>20||n[i+1]>Math.cos(40*Math.PI/180))continue;
      // Where an open edge runs back under the filled ground nothing shows.
      if(b.terrain.heights[Math.round(p[i+2]*2)*columns+Math.round(p[i]*2)]>p[i+1])continue;
      all++;
      // The sample the renderer reads: a cell and a half out along the normal.
      const at=(k:number)=>Math.round(p[i+k]*2+1.5*n[i+k]);
      if(b.terrain.control![4*(at(2)*columns+at(0))+1]>127)on++;
    }
    expect(all).toBeGreaterThan(20);
    return on/all;
  };
  const own=build();
  // Within two metres of the brow the sides of the crest's steps stand among level tops.
  expect(snow(own,12,18)).toBe(0);
  // Behind the lip the rock lies level, though the ground under it is cut to the foot:
  // white but for a sample here and there that the side of a step in the crest has.
  let white=0,tops=0;
  for(let row=24;row<=40;row++){
    expect(own.terrain.heights[row*columns+27]).toBeLessThan(12);
    for(const at of [27,26,25]){tops++;if(own.terrain.control![4*(row*columns+at)+1]===255)white++;}
  }
  expect(white/tops).toBeGreaterThan(0.8);
  // A face with its own layer leaves the ground's look alone.
  expect(snow(build(0),12,19)).toBeGreaterThan(0);
});
