import {beforeAll,expect,test} from "bun:test";
import {og} from "@origingame/engine";
import {loadNativeHost} from "../src/node/index.ts";

beforeAll(()=>{loadNativeHost();});

type Mesh={positions:Float32Array;normals:Float32Array;indices:Uint32Array};
type Box=[x0:number,y0:number,z0:number,x1:number,y1:number,z1:number];

/** Boxes with faces of their own, counter-clockwise from outside. */
function boxes(...all:Box[]):Mesh{
  const positions:number[]=[],normals:number[]=[],indices:number[]=[];
  for(const [x0,y0,z0,x1,y1,z1] of all)for(let axis=0;axis<3;axis++)for(const side of [0,1]){
    const lo=[x0,y0,z0],hi=[x1,y1,z1],u=(axis+1)%3,v=(axis+2)%3,first=positions.length/3;
    for(const [a,b] of [[0,0],[1,0],[1,1],[0,1]]){
      const p=[0,0,0],n=[0,0,0];
      p[axis]=side?hi[axis]:lo[axis];p[u]=a?hi[u]:lo[u];p[v]=b?hi[v]:lo[v];n[axis]=side?1:-1;
      positions.push(...p);normals.push(...n);
    }
    indices.push(...(side?[0,1,2,0,2,3]:[0,2,1,0,3,2]).map(i=>first+i));
  }
  return {positions:Float32Array.from(positions),normals:Float32Array.from(normals),indices:Uint32Array.from(indices)};
}
function age(desc:Parameters<typeof og.procgen.weathering>[0]){
  const r=og.procgen.weathering({seed:5,...desc});
  if(!r.ok)throw Error(r.reason);
  const m=r.value,count=m.positions.length/3;
  /** The mean of a field where the place and the way it faces pass. */
  const mean=(field:Float32Array,at:(p:number[],n:number[])=>boolean)=>{
    let sum=0,n=0;
    for(let i=0;i<count;i++)if(at([...m.positions.subarray(3*i,3*i+3)],[...m.normals.subarray(3*i,3*i+3)])){sum+=field[i];n++;}
    expect(n).toBeGreaterThan(0);
    return sum/n;
  };
  return {m,count,mean};
}
// Four walls 0.3 m thick round a room 3.4 m wide, and a flat roof 0.5 m past them.
const WALLS:Box[]=[[-2,0,-2,2,3,-1.7],[-2,0,1.7,2,3,2],[-2,0,-1.7,-1.7,3,1.7],[1.7,0,-1.7,2,3,1.7]];
const ROOF:Box=[-2.5,3,-2.5,2.5,3.2,2.5];
// The north wall within looks at the noon sun once the roof is gone, as the south wall does without.
const inside=(p:number[],n:number[])=>Math.abs(p[0])<1.6&&n[2]<-0.9&&Math.abs(p[2]-1.7)<1e-3&&p[1]<2.8;
const outside=(p:number[],n:number[])=>Math.abs(p[0])<1.6&&n[2]<-0.9&&Math.abs(p[2]+2)<1e-3&&p[1]<2.8;

test("a room stays as built, and ages from the year its roof falls",()=>{
  const common={...boxes(...WALLS),step:0.25,years:60,rustYears:15,fadeYears:40,rain:0.8,patchiness:0};
  const roof=boxes(ROOF);
  const kept=age({...common,shelters:[roof]}),fell=age({...common,shelters:[{...roof,gone:20}]}),never=age(common);
  const {m}=kept;
  for(const field of [m.sun,m.rain,m.runoff,m.fade,m.stain])expect(kept.mean(field,inside)).toBeLessThan(0.03);
  expect(kept.mean(m.fade,outside)).toBeGreaterThan(0.1);
  // Today both lie open; what they have been through differs.
  expect(fell.m.sun).toEqual(never.m.sun);
  // Halving every 40 sunny years, 60 years of it undo what 20 leave thrice over.
  const years=(r:typeof kept)=>r.mean(r.m.fade.map(f=>-40*Math.log2(1-f)),inside);
  expect(years(fell)).toBeCloseTo(20*fell.mean(fell.m.sun,inside),1);
  expect(years(never)).toBeCloseTo(60*fell.mean(fell.m.sun,inside),1);
  for(const key of ["rust","moss","stain"] as const){
    const [a,b,c]=[kept,fell,never].map(r=>r.mean(r.m[key],inside));
    expect(b).toBeGreaterThan(1.3*a);
    expect(c).toBeGreaterThan(1.3*b);
  }
});

test("the sun's side fades and the other grows moss, turned about south of the equator",()=>{
  const wall={...boxes([-3,0,-0.2,3,3,0.2]),step:0.25,years:60,patchiness:0,rain:0.8};
  // The sun rises in +x (azimuth 90), so -z looks south.
  const south=(_:number[],n:number[])=>n[2]<-0.9,north=(_:number[],n:number[])=>n[2]>0.9;
  for(const latitude of [50,-50]){
    const {m,mean}=age({...wall,latitude});
    const [sunny,shaded]=latitude>0?[south,north]:[north,south];
    expect(mean(m.fade,sunny)).toBeGreaterThan(2*mean(m.fade,shaded));
    expect(mean(m.moss,shaded)).toBeGreaterThan(1.2*mean(m.moss,sunny));
  }
  // Rain driven towards +z beats on -z alone.
  const {m,mean}=age({...wall,slant:{x:0,y:0.6}});
  expect(mean(m.rain,south)).toBeGreaterThan(0.2);
  expect(mean(m.rain,north)).toBe(0);
});

test("moss follows the climate's damp into the shade and leaves the sun's side clean",()=>{
  // An east-west wall with a low step along half of its shaded foot.
  const wall={...boxes([-6,0,-0.2,6,3,0.2],[-6,0,0.2,0,0.4,0.9]),step:0.2,years:200,mossYears:60,mossCover:1,latitude:45};
  const places={
    step:(p:number[],n:number[])=>n[1]>0.9&&p[1]<0.5&&p[0]<-1&&p[2]>0.3,
    foot:(p:number[],n:number[])=>n[2]>0.9&&p[1]<0.4&&p[0]>1&&p[2]<0.3,
    sunny:(_:number[],n:number[])=>n[2]<-0.9,
  };
  // The share of each place that moss has more than half covered.
  const [dry,mild,wet]=[0.1,0.55,0.9].map(rain=>{
    const {m,mean}=age({...wall,rain}),over=m.moss.map(v=>+(v>0.5));
    return {step:mean(over,places.step),foot:mean(over,places.foot),sunny:mean(over,places.sunny)};
  });
  expect(wet.step).toBeGreaterThan(0.8);
  expect(wet.foot).toBeGreaterThan(0.8);
  expect(wet.sunny).toBeLessThan(0.1);
  expect(mild.foot).toBeGreaterThan(0.1);
  expect(mild.foot).toBeLessThan(0.6);
  expect(Math.max(dry.step,dry.foot,dry.sunny)).toBeLessThan(0.05);
});

test("damp and light decide how far moss gets, the years only when",()=>{
  // An east-west wall with a low step along its shaded foot.
  const wall={...boxes([-3,0,-0.2,3,3,0.2],[-3,0,0.2,3,0.4,0.9]),step:0.25,rain:0.6,patchiness:0,mossYears:30};
  const places=[(p:number[],n:number[])=>n[1]>0.9&&p[1]<0.5,(_:number[],n:number[])=>n[2]<-0.9];
  const grown=(desc:object)=>{const {m,mean}=age({...wall,...desc});return places.map(on=>mean(m.moss,on)) as [number,number];};
  const [young,old,ancient,full]=[{years:20},{years:400},{years:10000},{years:10000,mossCover:1}].map(grown) as [number,number][];
  expect(young![0]).toBeLessThan(0.5*old![0]);
  for(const k of [0,1]){
    expect(ancient![k]!).toBeCloseTo(old![k]!,3);
    expect(ancient![k]!/full![k]!).toBeCloseTo(0.7,3);
  }
  expect(ancient![0]).toBeLessThanOrEqual(0.7);
  expect(ancient![1]).toBeLessThan(0.5*ancient![0]);
});

test("water runs off a level top, down what is below, and drips clear of what it hangs over",()=>{
  // A slab juts 0.6 m from a wall, 2 m up; a low step stands under its edge.
  const {m,mean}=age({...boxes([-2,0,-0.5,2,4,0],[-2,2,0,2,2.2,0.6],[-2,0,0.3,2,0.4,0.9]),step:0.1,rain:1});
  const middle=(p:number[])=>Math.abs(p[0])<1.5;
  const edge=(p:number[],n:number[])=>middle(p)&&n[2]>0.9&&Math.abs(p[2]-0.6)<1e-3;
  const under=(p:number[],n:number[])=>middle(p)&&n[2]>0.9&&Math.abs(p[2])<1e-3&&p[1]>0.6&&p[1]<1.9;
  const above=(p:number[],n:number[])=>middle(p)&&n[2]>0.9&&Math.abs(p[2])<1e-3&&p[1]>2.3&&p[1]<2.6;
  expect(mean(m.runoff,under)).toBeLessThan(0.02);
  expect(mean(m.runoff,edge)).toBeGreaterThan(mean(m.runoff,under)+0.1);
  expect(mean(m.runoff,above)).toBeGreaterThan(mean(m.runoff,under));
  // What drips lands on the step under the edge, which gets no more rain than its rim.
  const drip=(p:number[],n:number[])=>middle(p)&&n[1]>0.9&&Math.abs(p[1]-0.4)<1e-3&&Math.abs(p[2]-0.6)<0.09;
  const back=(p:number[],n:number[])=>middle(p)&&n[1]>0.9&&Math.abs(p[1]-0.4)<1e-3&&p[2]<0.45;
  expect(mean(m.runoff,drip)).toBeGreaterThan(mean(m.runoff,back)+0.1);
});

test("cutting keeps the shape and opens no seam",()=>{
  // Turned, so that no face lies along the grid.
  const flat=boxes(...WALLS,ROOF),[c,s]=[Math.cos(0.5),Math.sin(0.5)];
  const turn=(v:Float32Array)=>v.map((_,i)=>{const j=i-i%3,[x,y,z]=v.subarray(j,j+3);return [c*x+s*y,c*(c*y-s*x)+s*z,c*z-s*(c*y-s*x)][i%3];});
  const {m}=age({positions:turn(flat.positions),normals:turn(flat.normals),indices:flat.indices,step:0.4});
  const at=(i:number)=>m.positions.subarray(3*i,3*i+3),sides=new Map<string,number>();
  let area=0;
  for(let i=0;i<m.indices.length;i+=3){
    const t=[...m.indices.subarray(i,i+3)],[a,b,c]=t.map(at);
    const u=[0,1,2].map(k=>b[k]-a[k]),v=[0,1,2].map(k=>c[k]-a[k]);
    area+=Math.hypot(u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0])/2;
    for(let k=0;k<3;k++){
      const [p,q]=[at(t[k]),at(t[(k+1)%3])];
      // A tenth of it is left uncut on either side.
      for(let axis=0;axis<3;axis++)expect(Math.abs(p[axis]-q[axis])).toBeLessThan(1.2*0.4+1e-4);
      for(const [e,d] of [[`${p}|${q}`,1],[`${q}|${p}`,-1]] as const)sides.set(e,(sides.get(e)??0)+d);
    }
  }
  expect([...sides.values()].every(n=>n===0)).toBe(true);
  const box=([x0,y0,z0,x1,y1,z1]:Box)=>2*((x1-x0)*(y1-y0)+(y1-y0)*(z1-z0)+(z1-z0)*(x1-x0));
  expect(area).toBeCloseTo([...WALLS,ROOF].reduce((sum,b)=>sum+box(b),0),2);
});

test("what cannot be aged is refused with the reason",()=>{
  const cube=boxes([0,0,0,1,1,1]);
  const why=(desc:object)=>{const r=og.procgen.weathering({...cube,...desc});return r.ok?"":r.reason;};
  expect(why({})).toBe("");
  expect(why({indices:Uint32Array.of(0,1,99)})).toContain("indices");
  expect(why({bared:Float32Array.of(1)})).toContain("bared");
  expect(why({rain:2})).toContain("rain");
  expect(why({step:1e-4})).toContain("step");
  // What it looks out from is limited, not how many vertices are there: a million pass, to fail on the next check.
  const many=(count:number)=>why({positions:new Float32Array(3*count),normals:null,bared:Float32Array.of(1)});
  expect(many(1_100_000)).toContain("bared");
  expect(many(4_200_000)).toContain("4194304");
});
