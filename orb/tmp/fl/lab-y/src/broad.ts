import {og,defineSystem,type World,type SurfacePattern} from '@origingame/engine';

function must<T>(r:{ok:true;value:T}|{ok:false;reason:string}):T {
  if(!r.ok)throw Error(r.reason);
  return r.value;
}
const v=(x:number,y:number,z:number)=>({x,y,z});
function shot(w:World,position:ReturnType<typeof v>,target:ReturnType<typeof v>,fov:number){
  Object.assign(must(w.resource(og.Camera)),{position,quaternion:og.transform.lookAt(position,target),near:0.025,fov});
}
const W=160,D=128,STEP=0.5;
const hash=(i:number)=>{const s=Math.sin(i*127.1+3.7)*43758.5453;return s-Math.floor(s);};
const rocks=Array.from({length:44},(_,k)=>({x:(hash(k)-0.5)*50,z:-8+24*hash(k+100),r:0.9+1.6*hash(k+200)**2,h:0.6+0.5*hash(k+300)}));
// A bay: a gentle beach along z 0, a steep shore along x -20 and a gentle one along x 24, meeting it in two concave corners.
const ground=(x:number,z:number)=>{
  const h=Math.max(-0.07*z,Math.min(6,0.7*(-20-x)),0.07*(x-24));
  return h+0.08*Math.sin(x*0.21+z*0.13)*Math.sin(z*0.27-x*0.11);
};
const BENCH:[string,ReturnType<typeof v>][]=[['shore',v(0,1,0)],['open',v(0,1,300)]];
let SEA:any;
export const views={
  bench(w:World){
    for(const radius of [40,200])for(const [name,p] of BENCH){
      const n=60,t=[] as number[];let r;for(let i=0;i<n;i++){const a=performance.now();r=og.physics.breakingWater(w,p,radius);t.push(performance.now()-a);}
      t.sort((a,b)=>a-b);console.log(`BENCH ${name} r${radius} p50 ${t[n>>1].toFixed(4)} p95 ${t[Math.floor(n*0.95)].toFixed(4)} ms ${JSON.stringify(r)}`);
    }
  },

  edge(w:World){
    const out:string[]=[];
    for(const x of [-12,-9,-6,-3,0,3,6,9,12]){
      let found=NaN;
      for(let z=0;z<24;z+=0.02){const r=og.physics.waterHeight(w,SEA,x,z);const y=r.ok?r.value:NaN;if(y>ground(x,z)+0.002){found=z;break;}}
      out.push(`${x}:${found.toFixed(2)}:${ground(x,found).toFixed(3)}`);
    }
    console.log('EDGE '+out.join(' '));
  },
  bay(w:World){shot(w,v(3,9,26),v(-2,-2,0),68);},
  steep(w:World){shot(w,v(-9,3,11),v(-20,-0.6,0),58);},
  gentle(w:World){shot(w,v(12,3,13),v(24,-0.6,0),58);},
  shore(w:World){shot(w,v(-14,3.6,15),v(3,-0.6,-2),52);},
  low(w:World){shot(w,v(-6,1.6,6),v(1,-0.3,-1),50);},
};
const FALL=0;
export const Tide=defineSystem('LabTide',{reads:[og.Sea],writes:[og.Transform]},(q,time)=>{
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
  const water=must(w.spawn({position:v(0,0,0)}));SEA=water;
  must(w.insert(water,og.Water,{}));
  must(w.insert(water,og.Sea,{wind:{x:1,y:-5},swellHeight:0.6,swellPeriod:7,swellDirection:{x:0,y:-1},seabed:land}));
}
