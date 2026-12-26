import {og,defineSystem,type World,type SurfacePattern} from '@origingame/engine';

function must<T>(r:{ok:true;value:T}|{ok:false;reason:string}):T {
  if(!r.ok)throw Error(r.reason);
  return r.value;
}
const v=(x:number,y:number,z:number)=>({x,y,z});
function shot(w:World,position:ReturnType<typeof v>,target:ReturnType<typeof v>,fov:number){
  Object.assign(must(w.resource(og.Camera)),{position,quaternion:og.transform.lookAt(position,target),near:0.025,fov});
}
const W=48,D=32,STEP=0.125;
const hash=(i:number)=>{const s=Math.sin(i*127.1+3.7)*43758.5453;return s-Math.floor(s);};
const rocks=Array.from({length:44},(_,k)=>({x:(hash(k)-0.5)*20,z:-5+9*hash(k+100),r:0.15+0.5*hash(k+200)**2,h:0.6+0.5*hash(k+300)}));
const ground=(x:number,z:number)=>{
  let h=-0.11*z+0.1*Math.sin(x*0.7+z*0.5)*Math.sin(z*0.9-x*0.4)+0.025*Math.sin(x*3.1)*Math.sin(z*2.7);
  for(const r of rocks){const d=Math.hypot(x-r.x,z-r.z)/r.r;if(d<1)h=Math.max(h,-0.11*r.z+r.r*r.h*(1.5*Math.sqrt(1-d*d)-0.5));}
  return h;
};
export const views={
  shore(w:World){shot(w,v(-3.4,1.9,5.6),v(0.6,-0.2,0.4),52);},
  low(w:World){shot(w,v(-2,0.9,3.2),v(0.4,-0.05,0.2),50);},
};
const FALL=0.55;
export const Tide=defineSystem('LabTide',{reads:[og.Lake],writes:[og.Transform]},(q,time)=>{
  const t=Math.max(0,Math.min(1,(time.tick/60-4)/4)),y=-FALL*t*t*(3-2*t);
  for(const a of q.archetypes()){const p=a.column(og.Transform).position;for(let i=0;i<a.count;i++)p[3*i+1]=y;}
});
export function broad(w:World){
  const columns=W/STEP+1,rows=D/STEP+1,size={x:W,y:D};
  const heights=new Float32Array(columns*rows);
  for(let j=0;j<rows;j++)for(let i=0;i<columns;i++)heights[j*columns+i]=ground(i*STEP-W/2,j*STEP-D/2);
  function surface(pattern:SurfacePattern,r:number,g:number,b:number,seed:number,relief:number,moisture=0,alphaTest=0){
    const maps=must(og.procgen.surface({pattern,side:512,seed,relief,moisture,size:{x:1,y:1},weathering:0.66,color:{r,g,b}}));
    // Vary the threshold only at the thinning rim. Full-density shoots and mat stay opaque.
    if(alphaTest)for(let i=3;i<maps.albedo.length;i+=4)maps.albedo[i]=Math.min(255,52+maps.albedo[i]);
    if(pattern==='stone'||pattern==='granite')for(let i=1;i<maps.orm.length;i+=4)
      maps.orm[i]=Math.max(maps.orm[i],Math.round(255*(0.87-0.72*moisture)));
    const image=(key:'albedo'|'normal'|'orm')=>must(og.load.imagePixels(w,`pass/${seed}/${moisture}/${key}`,{width:maps.side,height:maps.side,kind:key==='albedo'?'color':'linear',rgba:maps[key]})).texture;
    const albedo=image('albedo'),normal=image('normal'),orm=image('orm');
    const material=must(og.render.standardMaterial(w,{map:albedo,normalMap:normal,roughness:1,metalness:1,roughnessMap:orm,metalnessMap:orm,aoMap:orm,alphaTest}));
    return {material,layer:{albedo,normal,tile:1,roughness:pattern==='stone'?0.95:0.84,displacement:relief}};
  }
  const gravel=surface('alluvium',0.135,0.12,0.101,733,0.018,0.05);
  const {data,geometry:field}=must(og.terrain.create(w,{columns,rows,size,heights,collision:true,layers:[gravel.layer]}));
  const land=must(w.spawn({}));
  must(w.insert(land,og.Collider,{shape:'heightfield',mesh:field}));
  must(w.insert(land,og.Terrain,{data,exposeSoil:true}));
  const water=must(w.spawn({position:v(0,0,0)}));
  must(w.insert(water,og.Water,{}));
  must(w.insert(water,og.Lake,{size:{x:W,y:D}}));
}
