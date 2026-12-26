import {beforeAll,expect,test} from "bun:test";
import {og} from "@origingame/engine";
import type {CreatureDesc,CreaturePart,CreatureResult} from "@origingame/engine";
import {loadNativeHost} from "../src/node/index.ts";
import {createEngine,type GameToken} from "../src/runtime.ts";
import {pigeon,robin} from "./fixtures/creatures/bird.ts";
import {clownfish} from "./fixtures/creatures/clownfish.ts";
import {deer} from "./fixtures/creatures/deer.ts";
import {fox} from "./fixtures/creatures/fox.ts";
import {bee,dragonfly} from "./fixtures/creatures/insect.ts";
import {griffin,peryton} from "./fixtures/creatures/mixed.ts";
import {trout} from "./fixtures/creatures/trout.ts";

beforeAll(()=>{loadNativeHost();});

// Sampled coarser than drawn: the contracts hold at any cell.
const coarse=(d:CreatureDesc):CreatureDesc=>({...d,cell:d.cell!*1.4});
const grow=(d:CreatureDesc):CreatureResult=>{const r=og.procgen.creature(d);if(!r.ok)throw Error(r.reason);return r.value;};
/** The description with some limbs' bones longer or shorter. */
const stretched=(d:CreatureDesc,limbs:string[],length:number):CreatureDesc=>({...d,limbs:d.limbs!.map(l=>limbs.includes(l.name!)?{...l,length}:l)});

/** Edges, by position, that do not join exactly two triangles facing one way. */
function openEdges({positions,indices}:CreaturePart):number{
  const ids=new Map<string,number>();
  const at=Array.from({length:positions.length/3},(_,i)=>{const k=`${positions[3*i]},${positions[3*i+1]},${positions[3*i+2]}`;let v=ids.get(k);if(v===undefined)ids.set(k,v=ids.size);return v;});
  const edges=new Set<number>();
  let bad=0;
  for(let i=0;i<indices.length;i+=3)for(let k=0;k<3;k++){
    const [a,b]=[at[indices[i+k]!]!,at[indices[i+(k+1)%3]!]!];
    const key=a*ids.size+b;
    if(edges.has(key))bad++;
    edges.add(key);
  }
  for(const key of edges)if(!edges.has(key%ids.size*ids.size+Math.floor(key/ids.size)))bad++;
  return bad;
}

test("one generator closes, binds and grounds a fox and a deer, their legs, trunk and tail at their extremes",()=>{
  const legs=["foreleg","hindleg"];
  for(const plan of [coarse(fox),coarse(deer)])for(const d of [plan,stretched(plan,legs,0.6),stretched(plan,legs,1.7),stretched(plan,["trunk"],0.7),stretched(plan,["trunk"],1.6),stretched(plan,["tail"],0.3),stretched(plan,["tail"],1.9)]){
    const c=grow(d);
    for(const p of c.parts){
      expect(openEdges(p)).toBe(0);
      for(let i=0;i<p.weights.length;i+=4){
        const sum=p.weights[i]!+p.weights[i+1]!+p.weights[i+2]!+p.weights[i+3]!;
        if(Math.abs(sum-1)>1e-5)throw Error(`${p.name} vertex ${i/4} weighs ${sum}`);
      }
    }
    expect(c.legs.length).toBe(4);
    expect(Math.min(...c.legs.map(l=>l.sole.y))).toBeCloseTo(0,5);
  }
},120_000);

test("og.groom grows the coat a creature carries, from the roots it anchors",()=>{
  const body=grow({...coarse(fox),roots:64}).parts[0]!;
  const made=createEngine(og.game({systems:[]}) as unknown as GameToken);
  if(!made.ok)throw Error(made.reason);
  const {world}=made.value;
  const coat=og.groom.create(world,body,{...body.coat,length:body.coatLength,roots:body.roots,guides:64,strands:256,segments:4});
  if(!coat.ok)throw Error(coat.reason);
  const guides=og.groom.guides(world,coat.value);
  if(!guides.ok)throw Error(guides.reason);
  const [t,b,c]=body.roots;
  const at=(axis:number)=>[1-b!-c!,b!,c!].reduce((sum,w,k)=>sum+w*body.positions[3*body.indices[3*t!+k]!+axis]!,0);
  for(const axis of [0,1,2])expect(guides.value[axis]!).toBeCloseTo(at(axis),4);
  made.value.destroy();
},30_000);

test("fins are closed, thinner than a cell, bound to the skeleton and refused where they cannot be",()=>{
  const c=grow(coarse(trout)),fin=c.parts.find(p=>p.name==="fin")!;
  expect(openEdges(fin)).toBe(0);
  // A closed surface facing outwards holds a positive volume.
  let volume=0;
  const at=(i:number)=>[0,1,2].map(a=>fin.positions[3*fin.indices[i]!+a]!) as [number,number,number];
  for(let i=0;i<fin.indices.length;i+=3){const [p,q,r]=[at(i),at(i+1),at(i+2)];volume+=(p[0]*(q[1]*r[2]-q[2]*r[1])+p[1]*(q[2]*r[0]-q[0]*r[2])+p[2]*(q[0]*r[1]-q[1]*r[0]))/6;}
  expect(volume).toBeGreaterThan(0);
  const bones=new Set<string>();
  for(let i=0;i<fin.weights.length;i+=4){
    expect(fin.weights[i]!+fin.weights[i+1]!+fin.weights[i+2]!+fin.weights[i+3]!).toBeCloseTo(1,5);
    for(let k=0;k<4;k++)if(fin.weights[i+k]!>0.5)bones.add(c.bones[fin.joints[i+k]!]!.name);
  }
  for(const name of ["caudal","pectoral.L","pectoral.R","pelvic.L","pelvic.R"])expect([...bones]).toContain(name);
  // The tail fin reaches behind the skeleton's last bone.
  expect(Math.min(...fin.positions.filter((_,i)=>i%3===2))).toBeLessThan(Math.min(...c.bones.map(b=>b.tail.z))-0.03);
  const trunk=trout.limbs![0]!,row=trunk.blades![0]!;
  const refused=(blades:object)=>{const r=og.procgen.creature({...trout,limbs:[{...trunk,blades:[{...row,...blades}]},...trout.limbs!.slice(1)]});expect(r.ok).toBe(false);};
  refused({part:"eye"});
  refused({blades:[]});
});

/** The texel of `map` under a vertex. */
const under=(p:CreaturePart,map:"color"|"normal"|"orm",i:number):number[]=>{
  const m=p.maps!,at=[0,1].map(k=>Math.min(m.side-1,Math.floor(p.uvs[2*i+k]!*m.side)));
  return [0,1,2,3].map(k=>m[map][4*(at[1]!*m.side+at[0]!)+k]!);
};

test("one plan grows a pigeon and a robin, closed, a flight feather on each quill's own bone",()=>{
  for(const plan of [pigeon,robin]){
    const c=grow(coarse(plan)),feather=c.parts.find(p=>p.name==="feather")!;
    for(const p of c.parts)expect(openEdges(p)).toBe(0);
    expect(c.legs.length).toBe(2);
    const moved=new Set<string>();
    for(let i=0;i<feather.weights.length;i++)if(feather.weights[i]!>0.5)moved.add(c.bones[feather.joints[i]!]!.name);
    const quills=c.bones.map(b=>b.name).filter(n=>/^(tertial|secondary|primary|rectrix)\d+/.test(n));
    expect(quills.length).toBeGreaterThan(40);
    expect(quills.filter(n=>!moved.has(n))).toEqual([]);
  }
},60_000);

test("one plan grows a bee and a dragonfly, millimetres thick, closed and standing on six feet",()=>{
  for(const plan of [bee,dragonfly]){
    const c=grow(coarse(plan));
    for(const p of c.parts)expect(openEdges(p)).toBe(0);
    expect(c.legs.length).toBe(6);
    const hip=c.bones.find(b=>b.name==="coxa1.L")!.head.y;
    for(const l of c.legs)expect(Math.abs(l.sole.y)/hip).toBeLessThan(0.05);
  }
},60_000);

test("limbs of two animals make one closed creature on four feet, and legs that cannot stand together are refused",()=>{
  for(const plan of [griffin,peryton]){
    const c=grow(coarse(plan));
    for(const p of c.parts)expect(openEdges(p)).toBe(0);
    expect(c.legs.length).toBe(4);
    expect(c.bones.filter(b=>/^bird-primary\d+/.test(b.name)).length).toBe(20);
    // One skin: some of it moves with a wing and its host's trunk alike.
    const [body]=c.parts,joined=new Set<string>();
    for(let i=0;i<body!.weights.length;i+=4){
      const on=[0,1,2,3].filter(k=>body!.weights[i+k]!>0.2).map(k=>c.bones[body!.joints[i+k]!]!.name);
      if(on.includes("ribs"))on.forEach(n=>joined.add(n));
    }
    expect([...joined]).toContain("bird-shoulder.L");
  }
  // A fox's forelegs do not reach the ground a deer's hind ones stand on.
  const short=fox.limbs!.find(l=>l.name==="foreleg")!;
  const r=og.procgen.creature({...deer,limbs:deer.limbs!.map(l=>l.name==="foreleg"?short:l)});
  expect(r.ok?"":r.reason).toContain("'foreleg' cannot stand beside 'hindleg'");
},60_000);

test("paint lies where the description puts it, whole across a chart's cut, and only where asked",()=>{
  const c=grow({...coarse(clownfish),texels:512}),[body,eye,fin]=["","eye","fin"].map(n=>c.parts.find(p=>p.name===n)!) as [CreaturePart,CreaturePart,CreaturePart];
  for(const p of [body,fin])expect([p.maps!.side,p.maps!.color.length,p.maps!.normal.length,p.maps!.orm.length]).toEqual([512,512*512*4,512*512*4,512*512*4]);
  expect(eye.maps!.side).toBe(128);
  // A vertex the cut runs through has a texel at either side of it.
  const twins=new Map<string,number>();
  let cut=0,apart=0;
  for(let i=0;i<body.positions.length/3;i++){
    const key=body.positions.subarray(3*i,3*i+3).join(),other=twins.get(key);
    if(other===undefined){twins.set(key,i);continue;}
    cut++;
    const [a,b]=[under(body,"color",i),under(body,"color",other)];
    if(Math.max(...a.map((v,k)=>Math.abs(v-b[k]!)))>40)apart++;
  }
  expect(cut).toBeGreaterThan(50);
  expect(apart/cut).toBeLessThan(0.05);
  // Along either flank it is orange crossed by three white bars.
  const joint=(name:string)=>c.bones.find(b=>b.name===name)!,head=joint("skull").head,end=joint("spine7").tail.z;
  for(const side of [1,-1]){
    const flank:[number,boolean][]=[];
    for(let i=0;i<body.positions.length/3;i++){
      const [x,y,z]=body.positions.subarray(3*i,3*i+3);
      if(x!*side<0.0005||Math.abs(y!-head.y)>0.002||z!<end||z!>head.z)continue;
      const [red,,blue]=under(body,"color",i);
      if(red!>150&&(blue!<60||blue!>200))flank.push([z!,blue!>200]);
    }
    flank.sort((a,b)=>b[0]-a[0]);
    expect(flank.filter(([,white],i)=>white&&i>0&&!flank[i-1]![1]).length).toBe(3);
  }
  // Scales tilt the normals behind the head alone.
  const tilt=(lo:number,hi:number)=>{let n=0,sum=0;for(let i=0;i<body.positions.length/3;i++){const z=body.positions[3*i+2]!;if(z<lo||z>hi)continue;const [x,y]=under(body,"normal",i);sum+=Math.abs(x!-127.5)+Math.abs(y!-127.5);n++;}return sum/n;};
  expect(tilt(joint("spine2").tail.z,joint("spine2").head.z)).toBeGreaterThan(2*tilt(head.z,head.z+0.006));
  expect(grow({...coarse(clownfish),texels:0}).parts.every(p=>p.maps===undefined||p.maps===null)).toBe(true);
  expect(grow({...coarse(fox),texels:64}).parts.every(p=>p.maps===undefined||p.maps===null)).toBe(true);
  const r=og.procgen.creature({...clownfish,limbs:clownfish.limbs!.map(l=>l.name==="trunk"?{...l,tones:[...l.tones!].reverse()}:l)});
  expect(r.ok?"":r.reason).toContain("tones");
},60_000);

test("the seed strays an individual and only when asked",()=>{
  const height=(change:CreatureDesc)=>Math.max(...grow({...coarse(fox),...change}).bones.map(b=>b.head.y));
  expect(height({seed:2})).toBe(height({}));
  expect(height({seed:2,variation:0.1})).not.toBe(height({seed:3,variation:0.1}));
},30_000);

test("a plan that cannot stand or bend is refused by name",()=>{
  const why=(change:(l:NonNullable<CreatureDesc["limbs"]>[number])=>typeof l)=>{
    const r=og.procgen.creature({...fox,limbs:fox.limbs!.map(l=>l.name==="foreleg"?change(l):l)});
    return r.ok?"":r.reason;
  };
  expect(why(l=>({...l,bones:l.bones!.map((b,i)=>i===2?{...b,min:10}:b)}))).toContain("radius");
  expect(why(l=>({...l,parent:"wing"}))).toContain("'wing'");
  expect(why(l=>({...l,bones:l.bones!.slice(0,2),sections:l.sections!.slice(0,4),masses:[]}))).toContain("a leg needs");
  expect(why(l=>({...l,girth:0.1}))).toContain("comes apart");
},30_000);
