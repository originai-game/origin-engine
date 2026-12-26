import {og,defineSystem,type World,type SurfacePattern} from '@origingame/engine';
function must<T>(r:{ok:true;value:T}|{ok:false;reason:string}):T { if(!r.ok)throw Error(r.reason); return r.value; }
const v=(x:number,y:number,z:number)=>({x,y,z});
function shot(w:World,position:ReturnType<typeof v>,target:ReturnType<typeof v>,fov:number){
  Object.assign(must(w.resource(og.Camera)),{position,quaternion:og.transform.lookAt(position,target),near:0.05,fov});
}
const W=200,D=200,STEP=0.5,LEVEL=0.7;
const sm=(a:number,b:number,x:number)=>{const t=Math.max(0,Math.min(1,(x-a)/(b-a)));return t*t*(3-2*t);};
const ground=(x:number,z:number)=>{
  let h=1.1+0.25*Math.sin(x*0.17+z*0.1)*Math.sin(z*0.21-x*0.09);
  h-=8*sm(12,70,z);
  h-=3.6*(1-sm(12,19,Math.hypot(x+40,z+28)));
  h-=2.2*(1-sm(3.5,6.2,Math.abs(z+30)))*sm(0,6,x);
  return h;
};
// What the effects do: `at` seconds after they start, for `life`.
type Part={at:number,life:number,from:[number,number,number],to?:[number,number,number],stir:any,grow?:[number,number]};
const PARTS:Record<string,Part[]>={
  lake:[{at:0,life:0.12,from:[-40,LEVEL,-28],stir:{radius:2.5,strength:1.6,splash:1}},
    {at:0.05,life:0.9,from:[-40,LEVEL,-28],grow:[2,16],stir:{kind:'ring',band:2,strength:0.8,splash:0.4}}],
  river:[{at:0,life:0.15,from:[40,LEVEL,-30],stir:{radius:2,strength:2,splash:1}}],
  sea:[{at:0,life:0.12,from:[0,0,132],stir:{radius:2.5,strength:1.6,splash:1}},
    {at:0.05,life:0.9,from:[0,0,132],stir:{kind:'ring',band:2,strength:0.8,splash:0.4},grow:[2,16]}],
  dash:[{at:0,life:1.4,from:[12,0,126],to:[-10,0,122],stir:{radius:1.4,strength:1.2,direction:v(-1,-1,0),splash:0.8}},
    ...Array.from({length:8},(_,k)=>({at:0.2+0.09*k,life:0.035,from:[-5+1.3*k,0,117.5] as [number,number,number],stir:{radius:0.12,strength:0.8,splash:0.8}}))],
  dry:[{at:0,life:0.5,from:[0,1.1,-60],stir:{radius:5,strength:2,splash:1}}],
};
let pool:any[]=[],live:{e:any,p:Part,start:number}[]=[],loop='',next=0,tick=0,SEA:any;
function fire(w:World,name:string){
  for(const p of PARTS[name]!)live.push({e:0,p,start:tick});
}
const Fx=defineSystem('LabFx',{reads:[og.Sea,og.Water],writes:[og.WaterStir,og.Transform]},(_q,time,w)=>advance(w as any,time.tick));
function advance(w:World,now:number){
  tick=now;
  if(loop&&tick>=next){fire(w,loop);next=tick+90;}
  live=live.filter(f=>{
    const t=(tick-f.start)/60-f.p.at;
    if(t<0)return true;
    if(t>=f.p.life){if(f.e){must(w.set(f.e,og.WaterStir,{radius:0}));pool.push(f.e);}return false;}
    const s=t/f.p.life,a=f.p.from,b=f.p.to??a,x=a[0]+(b[0]-a[0])*s,z=a[2]+(b[2]-a[2])*s;
    const h=a[1]===0?og.physics.waterHeight(w,SEA,x,z):null;
    const position=v(x,h&&h.ok?h.value:a[1],z);
    if(!f.e){f.e=pool.pop();must(w.set(f.e,og.WaterStir,{kind:'disc',strength:1,splash:0.5,direction:v(0,-1,0),...f.p.stir}));}
    must(w.set(f.e,og.Transform,{position}));
    if(f.p.grow)must(w.set(f.e,og.WaterStir,{...f.p.stir,radius:f.p.grow[0]+(f.p.grow[1]-f.p.grow[0])*s}));
    return true;
  });
}
const views:Record<string,(w:World)=>void>={
  vlake(w){shot(w,v(-40,7.5,-4),v(-40,0.2,-27),52);},
  vriver(w){shot(w,v(33,5,-19),v(41,0.7,-30),50);},
  vsea(w){shot(w,v(0,6,108),v(0,-0.3,126),52);},
};
const fires=Object.fromEntries(Object.keys(PARTS).flatMap(k=>[[`f${k}`,(w:World)=>fire(w,k)],[`l${k}`,()=>{loop=k;next=0;}]]));
export default og.game({
  commands:{...views,...fires,calm(){loop='';}},
  systems:[Fx],
  start(w){
    must(og.render.applyQuality(w,'high'));
    Object.assign(must(w.resource(og.DayNight)),{enabled:true,start:9.5,speed:0,azimuth:200});
    const columns=W/STEP+1,rows=D/STEP+1,size={x:W,y:D};
    const heights=new Float32Array(columns*rows);
    for(let j=0;j<rows;j++)for(let i=0;i<columns;i++)heights[j*columns+i]=ground(i*STEP-W/2,j*STEP-D/2);
    const maps=must(og.procgen.surface({pattern:'alluvium' as SurfacePattern,side:512,seed:733,relief:0.018,moisture:0.05,size:{x:1,y:1},weathering:0.66,color:{r:0.135,g:0.12,b:0.101}}));
    const image=(key:'albedo'|'normal'|'orm')=>must(og.load.imagePixels(w,`g/${key}`,{width:maps.side,height:maps.side,kind:key==='albedo'?'color':'linear',rgba:maps[key]})).texture;
    const {data,geometry:mesh}=must(og.terrain.create(w,{columns,rows,size,heights,collision:true,layers:[{albedo:image('albedo'),normal:image('normal'),tile:1,roughness:0.84,displacement:0.018}]}));
    const land=must(w.spawn({}));
    must(w.insert(land,og.Collider,{shape:'heightfield',mesh}));
    must(w.insert(land,og.Terrain,{data,exposeSoil:true}));
    const sea=must(w.spawn({position:v(0,0,0)}));SEA=sea;
    must(w.insert(sea,og.Water,{}));
    must(w.insert(sea,og.Sea,{wind:{x:1,y:-4},seabed:land}));
    const lake=must(w.spawn({position:v(-40,LEVEL,-28)}));
    must(w.insert(lake,og.Water,{}));must(w.insert(lake,og.Lake,{size:{x:42,y:42}}));
    const river=must(w.spawn({}));
    const path=must(og.path.create(w,{points:Array.from({length:18},(_,i)=>v(4+5*i,LEVEL-0.01*i,-30))}));
    must(w.insert(river,og.Water,{}));must(w.insert(river,og.River,{path,width:9,speed:1.2}));
    for(let i=0;i<16;i++){const e=must(w.spawn({}));must(w.insert(e,og.WaterStir,{radius:0}));pool.push(e);}
    views.vlake(w);
  },
});
