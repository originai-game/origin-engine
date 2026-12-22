import {beforeAll,expect,test} from "bun:test";
import {og} from "@origingame/engine";
import type {CreatureDesc,CreaturePart,CreatureResult} from "@origingame/engine";
import {loadNativeHost} from "../src/node/index.ts";
import {createEngine,type GameToken} from "../src/runtime.ts";
import {deer} from "./fixtures/creatures/deer.ts";
import {fox} from "./fixtures/creatures/fox.ts";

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
