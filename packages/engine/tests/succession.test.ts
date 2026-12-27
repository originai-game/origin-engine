import {beforeAll,expect,test} from "bun:test";
import {og} from "@origingame/engine";
import {loadNativeHost} from "../src/node/index.ts";

beforeAll(()=>{loadNativeHost();});

type Desc=NonNullable<Parameters<typeof og.procgen.succession>[0]>;
const BIRCH=0,BEECH=1;
/** A pioneer that needs the open, and what comes up under it. Kinds: seedling, tree, snag, log, stump. */
const species=[
  {forms:[{from:0,kind:0},{from:0.3,kind:1}],snag:2,log:3,stump:4,crown:2.5,height:14,growth:9,life:60,shade:0.1,seeds:3,arrival:1},
  {forms:[{from:0,kind:10},{from:0.3,kind:11}],snag:12,log:13,stump:14,crown:4,height:24,growth:28,life:260,shade:0.85,seeds:0.7,arrival:0.4,spread:10},
];
const wood={columns:81,rows:81,species,seed:7,step:2} satisfies Partial<Desc>;
function grow(desc:Partial<Desc>){
  const r=og.procgen.succession({...wood,...desc});
  if(!r.ok)throw Error(r.reason);
  const {instances,count,species:of,ages,sizes,dead,reach}=r.value,view=new DataView(instances.buffer,instances.byteOffset);
  const {startX=0,startZ=0}=desc;
  const plants=Array.from({length:count},(_,i)=>({
    x:view.getFloat32(32*i,true)+startX,z:view.getFloat32(32*i+8,true)+startZ,kind:view.getUint16(32*i+26,true),
    species:of[i],age:ages[i],size:sizes[i],dead:dead[i],
  }));
  return {plants,reach};
}
type Plant=ReturnType<typeof grow>["plants"][number];
const key=(p:Plant)=>`${p.x.toFixed(3)},${p.z.toFixed(3)}`;
/** The ground its living crowns would cover. */
const cover=(plants:Plant[],k:number)=>plants.filter(p=>p.species===k&&p.dead<0).reduce((sum,p)=>sum+(p.size*species[k].crown)**2,0);

test("a stand asked for later is the same stand, older",()=>{
  const young=grow({years:40}).plants,old=new Map(grow({years:60}).plants.map(p=>[key(p),p]));
  let alive=0;
  for(const p of young.filter(p=>p.dead<0)){
    const later=old.get(key(p));
    if(!later)continue; // Dead and rotted.
    expect(later.species).toBe(p.species);
    expect(later.size).toBeGreaterThanOrEqual(p.size);
    if(later.dead<0){expect(later.age).toBeCloseTo(p.age+20,3);alive++;}
    else expect(later.dead).toBeLessThanOrEqual(20);
  }
  expect(alive).toBeGreaterThan(50);
});

test("pioneers take bare soil and what bears shade takes over",()=>{
  const share=(years:number)=>{const {plants}=grow({years}),a=cover(plants,BIRCH),b=cover(plants,BEECH);return a/(a+b);};
  const [early,late]=[share(24),share(240)];
  expect(early).toBeGreaterThan(0.6);
  expect(late).toBeLessThan(0.3);
});

test("a felling leaves stumps, spares what lies outside and grows back from its pioneers",()=>{
  const area={kind:"circle",centre:{x:28,y:28},radius:16} as const;
  const small={columns:57,rows:57},cut:Partial<Desc>={...small,disturbances:[{year:150,area,minSize:0.2,leaves:"stumps"}]};
  const inside=(p:Plant)=>Math.hypot(p.x-28,p.z-28)<16,living=(p:Plant)=>p.dead<0;
  const [before,after]=[grow({...small,years:150}).plants,grow({...cut,years:150}).plants];
  expect(after.filter(p=>!inside(p))).toEqual(before.filter(p=>!inside(p)));
  expect(after.some(p=>inside(p)&&living(p)&&p.size>=0.2)).toBe(false);
  const stumps=after.filter(p=>p.dead===0&&(p.kind===4||p.kind===14));
  expect(stumps.length).toBe(before.filter(p=>inside(p)&&living(p)&&p.size>=0.2).length);
  // Twenty years on birches stand where the old wood lets none up.
  const birches=(plants:Plant[])=>plants.filter(p=>inside(p)&&living(p)&&p.species===BIRCH&&p.size>0.3).length;
  expect(birches(grow({...cut,years:170}).plants)).toBeGreaterThan(3*birches(grow({...small,years:170}).plants)+5);
  // One still to come has not happened.
  expect(grow({...small,disturbances:[{year:41}],years:40}).plants).toEqual(grow({...small,years:40}).plants);
});

test("a tile whose halo spans the reach grows what the whole does",()=>{
  const low=species.map(s=>({...s,crown:1.2,spread:1.5,seeds:20}));
  const fields=(startX:number,columns:number,halo:number)=>Float32Array.from({length:(columns+2*halo)*(41+2*halo)},(_,i)=>{
    const c=columns+2*halo,x=startX-halo+i%c,z=Math.floor(i/c)-halo;return 0.5+0.5*Math.sin(x*0.31+z*0.17);
  });
  const make=(startX:number,columns:number)=>grow({species:low.map(s=>({...s,habitat:[{field:0,min:0.5,max:1,fade:0.4}]})),years:12,startX,startZ:0,columns,rows:41,halo:19,fields:fields(startX,columns,19)});
  const whole=make(0,41),[left,right]=[make(0,21),make(20,21)];
  expect(whole.reach).toBeLessThanOrEqual(19);
  const sorted=(plants:Plant[])=>plants.map(p=>({...p,id:`${p.age} ${p.size} ${p.kind}`})).sort((a,b)=>a.id<b.id?-1:a.id>b.id?1:a.x-b.x);
  expect(whole.plants.length).toBeGreaterThan(100);
  const [parts,all]=[sorted([...left.plants,...right.plants]),sorted(whole.plants)];
  expect(parts.map(p=>p.id)).toEqual(all.map(p=>p.id));
  // Each tile's positions are 32-bit metres from its own corner.
  for(const [i,p] of parts.entries())expect(Math.hypot(p.x-all[i].x,p.z-all[i].z)).toBeLessThan(1e-4);
});

test("a young plant's own model stands at its own size",()=>{
  const heights=(size:number)=>{
    const r=og.procgen.succession({...wood,years:40,species:species.map(s=>({...s,forms:[{...s.forms[0],size},s.forms[1]]}))});
    if(!r.ok)throw Error(r.reason);
    const {instances,count}=r.value,view=new DataView(instances.buffer,instances.byteOffset);
    // A normal positive half float.
    const half=(at:number)=>{const h=view.getUint16(at,true);return 2**((h>>10)-15)*(1+(h&1023)/1024);};
    return Array.from({length:count},(_,i)=>({kind:view.getUint16(32*i+26,true),scale:half(32*i+22)}));
  };
  const [grown,own]=[heights(1),heights(0.25)];
  expect(own.map(p=>p.kind)).toEqual(grown.map(p=>p.kind));
  const young=(k:number)=>k===0||k===10;
  expect(grown.some(p=>young(p.kind))&&grown.some(p=>!young(p.kind))).toBe(true);
  for(const [i,p] of own.entries())expect(p.scale/grown[i].scale).toBeCloseTo(young(p.kind)?4:1,2);
});

test("what cannot grow is refused with the reason",()=>{
  const why=(desc:Partial<Desc>)=>{const r=og.procgen.succession({...wood,years:4,...desc});return r.ok?"":r.reason;};
  expect(why({})).toBe("");
  expect(why({species:[{forms:[]}]})).toContain("forms");
  expect(why({disturbances:[{year:1,species:[5]}]})).toContain("species");
  expect(why({heights:new Float32Array(3)})).toContain("heights");
});
