import { beforeAll, expect, test } from "bun:test";
import { og, type LandscapeDesc } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type GameToken } from "../src/runtime.ts";

beforeAll(() => { loadNativeHost(); });

test("a scanned variant keeps placement, banked ground and the other prototype", () => {
  const base = { kind: 1, shape: "gravel", prototype: true, size: 0.3 } as const;
  const recipe = {
    terrain: { columns: 33, rows: 33, size: { x: 4, y: 4 }, noise: { maxHeight: 1 } },
    layers: [{ kind: 1, radius: 0.2 }], weathering: 1, soilControl: true,
  };
  const variant = { ...base, kind: 2, variantOf: 1 };
  const a = must(og.procgen.landscape({ ...recipe, cover: [base, variant] }));
  const b = must(og.procgen.landscape({ ...recipe, cover: [base, { ...variant, model: "rock.glb" }] }));
  expect(a.cover.every(m => m.indices.length > 0)).toBe(true);
  expect(a.models).toEqual(["", ""]);
  expect(b.models).toEqual(["", "rock.glb"]);
  expect(b.placement).toEqual(a.placement);
  expect(b.terrain).toEqual(a.terrain);
  expect(b.soilControl).toEqual(a.soilControl);
  expect(b.cover[0]).toEqual(a.cover[0]);
  expect(b.cover[1].indices.length).toBe(0);
  expect(og.procgen.landscape({ ...recipe, cover: [{ ...base, model: " " }] }).ok).toBe(false);
});

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

test("a recipe restores all material pages and uses the requested channel on the final terrain", () => {
  const terrain = {
    columns: 33, rows: 17, size: { x: 8, y: 6 }, seed: 5381, noise: { maxHeight: 2 },
    stages: [{ kind: "materials", rules: [
      { layer: 0, bands: [{ input: "height", max: 1 }] },
      { layer: 5, bands: [{ input: "height", min: 1 }] },
    ] }],
  } as const;
  const layer = { seed: 621, kind: 17, radius: 0.35, density: [{ field: 6, min: 0.6, max: 1 }] };
  const recipe = { terrain, layers: [layer] };
  const a = must(og.procgen.landscape(recipe));
  const h = must(og.procgen.heightmap(terrain));
  expect(a.terrain).toEqual(h);
  const fields = h.heights.map((_, i) => h.control![4 * (h.heights.length + i) + 1] / 255);
  const b = must(og.procgen.place({
    columns: 33, rows: 17, spacingX: 0.25, spacingZ: 0.375, heights: h.heights, fields,
    layers: [{ ...layer, density: [{ field: 0, min: 0.6, max: 1 }] }],
  }));
  expect(b.count).toBeGreaterThan(0);
  expect(a.placement).toEqual(b);
  expect(must(og.procgen.landscape(JSON.parse(JSON.stringify(recipe))))).toEqual(a);
  expect(must(og.procgen.landscape({ ...recipe, terrain: { ...terrain, seed: 84671 } })).terrain.heights).not.toEqual(h.heights);
});

test("detail uses unquantized pinned scale, altitude and independent shape streams", () => {
  const heights = new Float32Array(9).fill(2);
  const recipe: LandscapeDesc = {
    terrain: { columns: 3, rows: 3, size: { x: 4, y: 2 } },
    edits: [{ kind: "pin", pins: [
      { kind: 1, position: { x: 1, y: 0.25, z: 1 }, scale: 1.0001 },
      { kind: 2, position: { x: 3, y: 0, z: 0.5 } },
    ] }],
    cover: [{ kind: 2, shape: "gravel", size: 0.125, seed: 43 }, { kind: 1, shape: "grass", size: 0.25, seed: 7 }, { kind: 5 }],
  };
  const a = must(og.procgen.landscape(recipe, heights));
  expect(a.placement.count).toBe(2);
  expect(a.cover[0]).toEqual(must(og.procgen.gravel({ sites: new Float32Array([3, 2, 0.5, 0.125]), seed: 43 })));
  expect(a.cover[1]).toEqual(must(og.procgen.grassTufts({ sites: new Float32Array([1, 2.25, 1, 0.250025]), seed: 7 })));
  expect(a.cover[2].indices.length).toBe(0);
});

test("a centred terrain cut removes corner-relative pins before growing their meshes", () => {
  const a = must(og.procgen.landscape({
    terrain: { columns: 17, rows: 9, size: { x: 8, y: 4 }, stages: [
      { kind: "edit", edits: [{ kind: "hole", area: { centre: { x: -2, y: 1 }, radius: 0.8 } }] },
    ] },
    edits: [{ kind: "pin", pins: [{ position: { x: 2.25, y: 0, z: 3.25 } }, { position: { x: 6.25, y: 0, z: 1.25 } }] }],
    cover: [{ shape: "gravel", size: 0.125 }],
  }, new Float32Array(17 * 9)));
  expect(a.placement.count).toBe(1);
  expect(a.cover[0]).toEqual(must(og.procgen.gravel({ sites: new Float32Array([6.25, 0, 1.25, 0.125]) })));
});

test("stone banks change the ground, keep pin offsets and leave distant heights alone", () => {
  const terrain = { columns: 65, rows: 17, size: { x: 2, y: 1 }, seed: 81 };
  const heights = new Float32Array(65 * 17);
  const recipe: LandscapeDesc = {
    terrain, soilRelief: 0.03,
    edits: [{ kind: "pin", pins: [
      { kind: 1, position: { x: 1, y: 0, z: 0.5 } },
      { kind: 2, position: { x: 1.1875, y: 0.125, z: 0.5 } },
    ] }],
    cover: [{ kind: 1, shape: "gravel", size: 0.225 }],
  };
  const a = must(og.procgen.landscape(recipe, heights));
  const b = must(og.procgen.landscape({ ...recipe, weathering: 1 }, heights));
  const h = b.terrain.heights;
  expect(a.terrain.heights).not.toEqual(heights);
  expect(h[0]).toBe(a.terrain.heights[0]);
  expect(h[8*65+38] - a.terrain.heights[8*65+38]).toBeCloseTo(0.021375, 5);
  expect(b.terrain.maxHeight).toBe(Math.max(...h));
  expect(b.terrain.minHeight).toBe(Math.min(...h));
  const bytes = b.placement.instances;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const at = view.getUint16(26, true) === 2 ? 0 : 32;
  expect(view.getFloat32(at+4, true)).toBeCloseTo(h[8*65+38]+0.125, 6);
  expect(b.cover[0].positions).not.toEqual(a.cover[0].positions);
  expect(og.procgen.landscape({ ...recipe, weathering: 2 }, heights).ok).toBe(false);
});

test("one local prototype replaces all stone copies without changing sediment or placement", () => {
  const terrain = { columns: 33, rows: 33, size: { x: 1, y: 1 } };
  const heights = new Float32Array(33 * 33);
  const sites = [0.25, 0.75].map(x => ({ position: { x, y: 0, z: 0.5 }, scale: 1.25 }));
  const build = (prototype:boolean) => must(og.procgen.landscape({
    terrain, weathering: 1, edits: [{ kind: "pin", pins: sites }],
    cover: [{ prototype, shape: "gravel", seed: 81, size: 0.125 }],
  }, heights));
  const a = build(false), b = build(true);
  expect(b.placement).toEqual(a.placement);
  expect(b.terrain.heights).toEqual(a.terrain.heights);
  // One copy of two, with its edges worn by one subdivision.
  expect(b.cover[0].indices.length * 2).toBe(a.cover[0].indices.length * 4);
  expect(b.cover[0].positions.every(x => Math.abs(x) < 0.2)).toBe(true);
});

test("a slab is a closed block with flat, sharp faces, as thick as its rock's bed",()=>{
  const made=(thickness:number,seed:number,more:{aspect?:number,broken?:number,age?:number}={})=>must(og.procgen.landscape({terrain:{columns:3,rows:3,size:{x:4,y:4}},layers:[{kind:1,radius:1}],
    cover:[{kind:1,shape:"slab",prototype:true,size:0.5,seed,thickness,...more}]},new Float32Array(9))).cover[0]!;
  for(const [thickness,seed] of [[0.1,3],[0.35,4],[1,5]] as const){
    const {positions:p,indices,joins}=made(thickness,seed);
    // It is rock: passed on to bufferGeometry, it runs into what it lies against.
    expect(joins).toBe(true);
    const at=(i:number)=>[p[3*i]!,p[3*i+1]!,p[3*i+2]!] as [number,number,number];
    // Six times the volume its faces close round, and how often each edge is walked either way.
    let volume=0;
    const walked=new Map<string,number>();
    const name=(v:readonly number[])=>v.map(x=>Math.round(x*1e5)).join();
    for(let i=0;i<indices.length;i+=3){
      const t=[at(indices[i]!),at(indices[i+1]!),at(indices[i+2]!)] as const,[a,b,c]=t;
      volume+=a[0]*(b[1]*c[2]-b[2]*c[1])+a[1]*(b[2]*c[0]-b[0]*c[2])+a[2]*(b[0]*c[1]-b[1]*c[0]);
      for(const [u,v] of [[a,b],[b,c],[c,a]] as const){
        const [m,n]=[name(u),name(v)];
        walked.set(m<n?`${m} ${n}`:`${n} ${m}`,(walked.get(m<n?`${m} ${n}`:`${n} ${m}`)??0)+(m<n?1:-1));
      }
    }
    expect([...walked.values()].every(n=>n===0)).toBe(true);
    expect(volume).toBeGreaterThan(0);
    const span=(k:number)=>{const v=p.filter((_,i)=>i%3===k);return Math.max(...v)-Math.min(...v);};
    const length=Math.max(span(0),span(2));
    expect(length).toBeGreaterThan(0.6);
    expect(length).toBeLessThan(1.5);
    expect(span(1)).toBeGreaterThan(0.6*thickness);
    expect(span(1)).toBeLessThan(1.3*thickness+0.3);
  }
  expect(made(0.35,4)).toEqual(made(0.35,4));
  expect(made(0.35,5).positions).not.toEqual(made(0.35,4).positions);
  // A corner broken off gives a block one side more, of four corners; its bed and joints keep their lengths.
  const corners=(broken:number)=>made(0.35,4,{broken}).positions.length;
  expect(corners(0)).toBeLessThan(corners(0.5));
  expect(corners(0.5)).toBeLessThan(corners(1));
  // Paler fresh than long lain, and of the same shape.
  const light=(age:number)=>{const c=made(0.35,4,{age}).colors;return c.reduce((s,v)=>s+v,0)/c.length;};
  expect(light(0)).toBeGreaterThan(1.15*light(0.5));
  expect(light(0.5)).toBeGreaterThan(1.3*light(1));
  expect(made(0.35,4,{age:1}).positions).toEqual(made(0.35,4).positions);
  // Narrower by the aspect: over many blocks, however each is turned.
  const area=(aspect:number)=>[1,2,3,4,5,6,7,8].reduce((sum,seed)=>{
    const {positions:p,indices}=made(0.35,seed,{aspect,broken:0});
    for(let i=0;i<indices.length;i+=3){
      const [a,b,c]=[0,1,2].map(k=>3*indices[i+k]!) as [number,number,number];
      sum+=Math.abs((p[b]!-p[a]!)*(p[c+2]!-p[a+2]!)-(p[b+2]!-p[a+2]!)*(p[c]!-p[a]!));
    }
    return sum;
  },0);
  expect(area(0.3)/area(0.72)).toBeGreaterThan(0.3);
  expect(area(0.3)/area(0.72)).toBeLessThan(0.55);
});

test("a tuft of moss has two coarser levels as wide and as tall",()=>{
  const size=0.02,{cover,coarse,far,coarseErrors,farErrors}=must(og.procgen.landscape({terrain:{columns:3,rows:3,size:{x:4,y:4}},layers:[{kind:1,radius:1}],
    cover:[{kind:1,shape:"moss",prototype:true,size,seed:3}]},new Float32Array(9)));
  const levels=[cover[0]!,coarse[0]!,far[0]!];
  expect(levels[1]!.indices.length).toBeLessThan(levels[0]!.indices.length/4);
  expect(levels[2]!.indices.length).toBeLessThan(levels[1]!.indices.length/2);
  expect(farErrors[0]!).toBeGreaterThan(coarseErrors[0]!);
  for(const {positions:p,indices} of levels){
    // Its shoots face outwards, so that the near side is the one drawn: round a point at their feet they enclose a volume.
    const at=(i:number)=>[p[3*i]!,p[3*i+1]!+0.1*size,p[3*i+2]!] as const;
    let volume=0;
    for(let i=0;i<indices.length;i+=3){
      const [a,b,c]=[at(indices[i]!),at(indices[i+1]!),at(indices[i+2]!)] as const;
      volume+=a[0]*(b[1]*c[2]-b[2]*c[1])+a[1]*(b[2]*c[0]-b[0]*c[2])+a[2]*(b[0]*c[1]-b[1]*c[0]);
    }
    expect(volume).toBeGreaterThan(0);
    const reach=(k:number)=>Math.max(...p.filter((_,i)=>i%3===k).map(Math.abs));
    expect(reach(1)).toBeGreaterThan(0.6*size);
    expect(reach(1)).toBeLessThan(1.05*size);
    expect(Math.max(reach(0),reach(2))).toBeGreaterThan(0.45*size);
    expect(Math.max(reach(0),reach(2))).toBeLessThan(1.8*size);
  }
});

test("a tuft of grass has two coarser levels along the same blades",()=>{
  for(const seed of [3,8,21]){
    const size=0.2,{cover,coarse,far,coarseErrors,farErrors}=must(og.procgen.landscape({terrain:{columns:3,rows:3,size:{x:4,y:4}},layers:[{kind:1,radius:1}],
      cover:[{kind:1,shape:"grass",prototype:true,size,seed,dry:0.5}]},new Float32Array(9)));
    const [fine,middle,last]=[cover[0]!,coarse[0]!,far[0]!];
    expect(middle.indices.length).toBeLessThan(fine.indices.length/6);
    expect(last.indices.length).toBeLessThan(middle.indices.length/3);
    expect(farErrors[0]!).toBeGreaterThan(coarseErrors[0]!);
    // The middle of each row of vertices: every third of the fine blades, between the two of the coarser.
    const at=(p:Float32Array,i:number)=>[p[3*i]!,p[3*i+1]!,p[3*i+2]!];
    const ribs=Array.from({length:fine.positions.length/9},(_,i)=>at(fine.positions,3*i+1));
    const strayed=(of:typeof fine,rows:number)=>{
      const mid=Array.from({length:of.positions.length/6},(_,i)=>at(of.positions,2*i).map((v,k)=>(v+at(of.positions,2*i+1)[k]!)/2));
      return ribs.map(q=>Math.min(...mid.flatMap((a,i)=>{
        if(i%rows===rows-1)return [];
        const d=mid[i+1]!.map((v,k)=>v-a[k]!),t=Math.max(0,Math.min(1,d.reduce((n,v,k)=>n+v*(q[k]!-a[k]!),0)/d.reduce((n,v)=>n+v*v,0)));
        return [Math.hypot(...a.map((v,k)=>v+t*d[k]!-q[k]!))];
      })));
    };
    const near=strayed(middle,5),off=strayed(last,3);
    expect(Math.max(...near)).toBeLessThan(coarseErrors[0]!);
    // Half its blades are gone; those that stay keep their way.
    expect(off.filter(d=>d<farErrors[0]!).length/off.length).toBeGreaterThan(0.5);
  }
});

test("soil channels conserve weight and shade contacts without changing placement or masks", () => {
  const recipe: LandscapeDesc = {
    terrain: {columns: 33, rows: 17, size: {x: 2, y: 2}, stages: [
      {kind:"materials",rules:[{layer:0,bands:[{input:"height",min:-1}]}]},
    ]},
    edits: [{kind:"pin", pins:[{position:{x:0.5,y:0,z:1.5}}]}],
    cover: [{shape:"grass",size:0.5}],
  };
  const heights = new Float32Array(33*17);
  const a = must(og.procgen.landscape(recipe, heights));
  const b = must(og.procgen.landscape({...recipe,soilControl:true}, heights));
  expect(a.soilControl).toBeNull();
  expect(b.terrain).toEqual(a.terrain);
  expect(b.placement).toEqual(a.placement);
  const page = b.soilControl!;
  expect(page.length).toBe(4*heights.length);
  const centre = 4*(12*33+8);
  expect(page[centre+3]).toBe(255);
  expect(page[centre+4+3]).toBeGreaterThan(page[centre+4*33+3]);
  expect(page[3]).toBe(0);
  for (let i=0;i<page.length;i+=4) expect(page[i]+page[i+1]+page[i+2]+page[i+3]).toBe(255);
});

test("prototype choices are spatial, preserve banks and reject ambiguous source kinds", () => {
  const terrain = {columns:65,rows:17,size:{x:4,y:1},seed:58};
  const heights = new Float32Array(65*17);
  const pins = Array.from({length:24},(_,i)=>({kind:1,position:{x:(i+1)/8,y:0,z:0.5}}));
  const base = {kind:1,prototype:true,shape:"gravel",size:0.09,seed:54} as const;
  const alt = {...base,kind:2,variantOf:1,seed:321};
  const recipe:LandscapeDesc = {terrain,weathering:1,soilControl:true,edits:[{kind:"pin",pins}],cover:[base,alt]};
  const a=must(og.procgen.landscape(recipe,heights));
  const b=must(og.procgen.landscape({...recipe,cover:[base]},heights));
  expect(a.terrain).toEqual(b.terrain);
  expect(a.soilControl).toEqual(b.soilControl);
  const kinds=(bytes:Uint8Array)=>{
    const view=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength);
    return Array.from({length:bytes.length/32},(_,i)=>[view.getFloat32(i*32,true),view.getUint16(i*32+26,true)]).sort((a,b)=>a[0]-b[0]);
  };
  const choices=kinds(a.placement.instances);
  expect(new Set(choices.map(x=>x[1])).size).toBe(2);
  const reversed=must(og.procgen.landscape({...recipe,edits:[{kind:"pin",pins:[...pins].reverse()}]},heights));
  expect(kinds(reversed.placement.instances)).toEqual(choices);
  expect(og.procgen.landscape({...recipe,layers:[{kind:2}]},heights).ok).toBe(false);
  expect(og.procgen.landscape({...recipe,cover:[base,alt,{...alt,kind:3,variantOf:2}]},heights).ok).toBe(false);
});

test("fallen leaves and forked twigs expand at sites and as local prototypes",()=>{
  for(const shape of ["litter","twig"] as const){
    const build=(prototype:boolean)=>must(og.procgen.landscape({
      terrain:{columns:9,rows:9,size:{x:2,y:2}},
      edits:[{kind:"pin",pins:[{position:{x:1,y:0,z:1}},{position:{x:1.5,y:0,z:1}}]}],
      cover:[{shape,prototype,size:0.18,seed:13}],
    },new Float32Array(81))).cover[0];
    const a=build(true), b=build(false);
    expect(a.indices.length).toBeGreaterThan(0);
    expect(b.indices.length).toBe(2*a.indices.length);
    expect(a.positions.every(x=>Math.abs(x)<0.18)).toBe(true);
    expect(b.positions.every((x,i)=>i%3===1 || x>0.8)).toBe(true);
    expect(b.indices.every(i=>3*i<b.positions.length)).toBe(true);
    expect(b.colors.length).toBe(b.positions.length);
    expect(b.uvs.length*3).toBe(b.positions.length*2);
  }
});

test("botanical flowers keep wind anchors, separate petals from veins and preserve coverage", () => {
  const d = { kind: "daisy", seed: 5385 } as const;
  const a = must(og.procgen.plant(d));
  const b = must(og.procgen.plant({ ...d, botanical: true }));
  expect(a.textures.finish).toBeNull();
  expect(b.flowerCount).toBeGreaterThan(0);
  expect(b.flowerCount).toBe(a.flowerCount);
  expect(b.leafCount).toBe(a.leafCount);
  expect(b.levels[0].error).toBeGreaterThan(0);
  expect(b.levels[0].leaves!.indices.length).toBeLessThan(b.leaves!.indices.length);
  const m = b.leaves!;
  expect(m.indices.length).toBeGreaterThan(a.leaves!.indices.length);
  expect(m.windLeaf.length * 3).toBe(m.positions.length * 4);
  expect(m.normals.every(Number.isFinite)).toBe(true);
  expect(m.indices.every(i => 3*i < m.positions.length)).toBe(true);
  for (const u of [0.25,0.75]) expect(m.uvs.some((x,i) => i%2 === 0 && x === u)).toBe(true);
  const { width: side, rgba } = b.textures.finish!;
  expect(a.textures.leafNormal).toBeNull();
  const normal=b.textures.leafNormal!;
  expect(normal.width).toBe(side);
  expect(normal.rgba.some((x,i)=>i%4===0 && x>145)).toBe(true);
  expect(normal.rgba.every((x,i)=>i%4!==2 || x>=128)).toBe(true);
  const depth = (u:number) => rgba[4*(side*side/2+side*u)];
  expect(depth(0.25)).toBeGreaterThan(depth(0.125));
  expect(depth(0.25)).toBeGreaterThan(depth(0.75));
  // Leaves are cut to their outline, petals drawn whole beside them.
  const cut = b.textures.leaves!;
  const alpha = (from:number,to:number) => cut.rgba.filter((_,i) => i%4 === 3 && (i>>2)%cut.width >= from*cut.width && (i>>2)%cut.width < to*cut.width);
  expect(alpha(0.5,1).every(x => x === 255)).toBe(true);
  expect(alpha(0,0.5)).toContain(0);
  expect(alpha(0,0.5)).toContain(255);
});

test("a plant's images load as they are, its leaves saying how many pictures they hold", () => {
  const cards = must(og.procgen.plant({ kind: "fern", botanical: true })).textures;
  const alone = must(og.procgen.plant({ levels: 1, leaves: { count: 6 } })).textures;
  expect([cards.leaves!.cutout, alone.leaves!.cutout, cards.bark.cutout, cards.leafNormal!.cutout]).toEqual([4, 1, 0, 0]);
  expect([cards.leaves!.kind, cards.bark.kind, cards.barkNormal.kind, cards.leafNormal!.kind, cards.finish!.kind]).toEqual(["color", "color", "linear", "linear", "linear"]);
  const loaded: boolean[] = [];
  const engine = must(createEngine(og.game({ start(w) {
    for (const [name, image] of Object.entries(cards)) loaded.push(og.load.imagePixels(w, name, image!).ok);
  } }) as unknown as GameToken));
  engine.destroy();
  expect(loaded).toEqual([true, true, true, true, true]);
});

test("broad leaves say how thick they are, vein by vein, few or many", () => {
  for (const count of [6, 60]) {
    const { finish, leaves } = must(og.procgen.plant({ levels: 1, leaves: { count } })).textures;
    const depth = finish!.rgba.filter((_, i) => i % 4 === 0);
    expect([finish!.kind, leaves!.width % finish!.width]).toEqual(["linear", 0]);
    expect(Math.max(...depth)).toBeGreaterThan(4 * Math.min(...depth));
  }
  expect(must(og.procgen.plant({ kind: "pine", levels: 1 })).textures.finish).toBeNull();
});

test("a plant's leaves are cut to the outline it is given, which only a blade takes", () => {
  const leaves = (outline: object) => must(og.procgen.plant({ levels: 1, leaves: { count: 6, outline } })).textures.leaves!;
  const held = (outline: object) => {
    const { rgba } = leaves(outline);
    return rgba.filter((x,i) => i%4 === 3 && x >= 128).length / (rgba.length/4);
  };
  const oak = { lobes: 4, lobeDepth: 0.4, lobeRound: 0.9, teeth: 0, widest: 0.6, tip: 0.15, base: 0.55 };
  expect(held({ ...oak, lobeDepth: 0.8 })).toBeLessThan(0.95 * held(oak));
  expect(held(oak)).toBeLessThan(0.95 * held({ ...oak, lobes: 0 }));
  for (const plant of [{ leaves: { shape: "needles", outline: oak } }, { leaves: { outline: oak }, leafMesh: { positions: new Float32Array([0,0,0,1,0,0,0,1,0]) } }] as const)
    expect(og.procgen.plant(plant).ok).toBe(false);
});

test("a plant whose twigs stand in rows takes no force unless it is told one", () => {
  const wood = (rows: number, force: { forceStrength?: number } = {}) =>
    must(og.procgen.plant({ levels: 2, seed: 3, levelsSpec: [{}, {}, { rows }], ...force })).wood.positions;
  expect(wood(2)).toEqual(wood(2, { forceStrength: 0 }));
  expect(wood(2)).not.toEqual(wood(2, { forceStrength: 0.015 }));
  expect(wood(0)).toEqual(wood(0, { forceStrength: 0.015 }));
});

test("a shade-tolerant plant keeps low limbs among neighbours, as a spruce does unless told not to", () => {
  const foot = (desc: object) => {
    const high = must(og.procgen.plant({ seed: 3, stand: 2, ...desc })).leaves!.positions.filter((_, i) => i % 3 === 1).sort();
    return high[Math.floor(high.length / 50)]!;
  };
  const own = { growth: "evergreen", levels: 1, levelsSpec: [{ length: 15, children: 60, start: 0.05 }, { length: 2 }], leaves: { count: 6 } };
  expect(foot({ ...own, shadeTolerant: true })).toBeLessThan(foot(own) - 0.4);
  expect(foot({ kind: "spruce" })).toBeLessThan(foot({ kind: "spruce", shadeTolerant: false }) - 0.4);
}, 30_000);

test("bad rules and over-budget recipes fail instead of thinning the landscape", () => {
  const terrain = { columns: 9, rows: 9, noise: {}, size: { x: 4, y: 4 } };
  expect(og.procgen.landscape({ terrain, cover: [{ kind: 1 }, { kind: 1 }] }).ok).toBe(false);
  const pins = Array.from({ length: 4097 }, () => ({ kind: 1 }));
  const overflow = og.procgen.landscape({ terrain, edits: [{ kind: "pin", pins: [...pins, ...pins.map(() => ({ kind: 2 }))] }], cover: [{ kind: 1 }, { kind: 2 }] });
  expect(overflow.ok ? "" : overflow.reason).toContain("8192");
  expect(og.procgen.landscape({ terrain, layers: [{ scaleField: 1 }] }).ok).toBe(false);
  expect(og.procgen.landscape({ terrain: { ...terrain, columns: 4097, rows: 4097 } }).ok).toBe(false);
  expect(og.procgen.landscape({ terrain, cover: [{ dry: -1 }] }).ok).toBe(false);
});

test("a placed copy stands where og.terrain.sample finds the ground, whichever way its cell splits", () => {
  // Every cell a saddle, metres from bilinear at its middle and split along either diagonal.
  const n = 17, spacing = 4, size = (n - 1) * spacing;
  const heights = Float32Array.from({ length: n * n }, (_, i) => {
    const [c, r] = [i % n, Math.floor(i / n)];
    return (c * r) % 5 * 1.7 + ((c + 2 * r) % 3) * 2.3;
  });
  const placed = must(og.procgen.place({ columns: n, rows: n, spacingX: spacing, spacingZ: spacing, heights,
    layers: [{ kind: 1, radius: 1 }] }));
  expect(placed.count).toBeGreaterThan(500);
  const at = new DataView(placed.instances.buffer, placed.instances.byteOffset);
  const [xz, y]: [number[], number[]] = [[], []];
  for (let k = 0; k < placed.count; k++) {
    xz.push(at.getFloat32(32 * k, true), at.getFloat32(32 * k + 8, true));
    y.push(at.getFloat32(32 * k + 4, true));
  }
  let worst = Infinity;
  const engine = must(createEngine(og.game({ start(w) {
    const { data } = must(og.terrain.create(w, { columns: n, rows: n, size: { x: size, y: size }, heights }));
    const ground = must(og.terrain.samplePoints(w, { data, origin: { x: size / 2, y: 0, z: size / 2 }, xz: Float32Array.from(xz) }));
    worst = Math.max(...y.map((v, k) => Math.abs(v - ground.heights[k])));
  } }) as unknown as GameToken));
  engine.destroy();
  expect(worst).toBeLessThan(0.001);
});
