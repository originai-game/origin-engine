import {og,type World,type SurfacePattern} from '@origingame/engine';

function must<T>(r:{ok:true;value:T}|{ok:false;reason:string}):T {
  if(!r.ok)throw Error(r.reason);
  return r.value;
}
const v=(x:number,y:number,z:number)=>({x,y,z});
function shot(w:World,position:ReturnType<typeof v>,target:ReturnType<typeof v>,fov:number){
  Object.assign(must(w.resource(og.Camera)),{position,quaternion:og.transform.lookAt(position,target),near:0.025,fov});
}
// A river 3 m wide and 980 m long to a 6 m fall, with rocks over 300..330 and 700..730 m of it.
const LONG=96,WIDE=32,STEP=0.25,LIP=1e9;
const middle=(x:number)=>3*Math.sin(x*0.02)*Math.min(1,Math.abs(x-LIP)/60);
const level=(x:number)=>20-0.004*x-(x>LIP?6:0);
const hash=(i:number)=>{const s=Math.sin(i*127.1+3.7)*43758.5453;return s-Math.floor(s);};
const rocks=[34,50].flatMap((from,g)=>Array.from({length:26},(_,i)=>{const k=g*40+i*4,x=from+30*hash(k);
  return {x,z:middle(x)+2.6*(hash(k+1)-0.5),r:0.35+0.4*hash(k+2),h:0.35+0.3*hash(k+3)};}));
const at=(x:number,z:number,up:number)=>v(x-LONG/2,level(x)+up,z+middle(x));
const BENCH:[string,ReturnType<typeof v>][]=[['rocks',at(43,0,1)],['fall',at(60,0,1)],['bank',at(50,8,2)]];
let river:ReturnType<typeof must<any>>;
const course=(w:World,drop:number)=>must(og.path.create(w,{points:Array.from({length:23},(_,i)=>at(3+4*i,0,-drop))}));
const DROP=0.5;
const falls=Object.fromEntries(Array.from({length:9},(_,k)=>[`f${k}`,(w:World)=>{must(w.set(river,og.River,{path:course(w,DROP*k/8)}));}]));
export const views={
  ...falls,
  level(w:World){const o=[];for(const x of [20,43,70]){const r=must(og.physics.water(w,at(x,0,-0.7)));o.push(r?(r.height-level(x)).toFixed(3):'dry');}console.log('LEVEL '+o.join(' '));},
  bench(w:World){
    for(const radius of [40,200])for(const [name,p] of BENCH){
      const n=60,t=[] as number[];let r;for(let i=0;i<n;i++){const a=performance.now();r=og.physics.breakingWater(w,p,radius);t.push(performance.now()-a);}
      t.sort((a,b)=>a-b);console.log(`BENCH ${name} r${radius} p50 ${t[n>>1].toFixed(4)} p95 ${t[Math.floor(n*0.95)].toFixed(4)} ms ${JSON.stringify(r)}`);
    }
  },

  rocks(w:World){shot(w,at(34,3.4,2.1),at(43,-0.6,-0.6),52);},
  rocksb(w:World){shot(w,at(732,-2.8,1.6),at(714,0.2,-0.4),50);},
  rockslow(w:World){shot(w,at(305,-2.2,0.9),at(311,0.6,-0.3),50);},
  plain(w:World){shot(w,at(500,-1,1.5),at(516,0,-0.2),54);},
  lip(w:World){shot(w,at(971,0.7,1.6),at(980,0,-0.4),54);},
  below(w:World){shot(w,at(995,3.2,2.2),at(981,0,2.2),58);},
  pool(w:World){shot(w,at(991,-1.5,1.6),at(983,0,0),56);},
};
export function broad(w:World){
  const columns=LONG/STEP+1,rows=WIDE/STEP+1,size={x:LONG,y:WIDE};
  const heights=new Float32Array(columns*rows);
  for(let j=0;j<rows;j++)for(let i=0;i<columns;i++){
    const x=i*STEP,z=j*STEP-WIDE/2,s=Math.abs(z-middle(x));
    const bank=(s-1.5)*0.55+0.12*Math.sin(x*0.9+z)*Math.sin(z*1.3-x*0.31)*Math.min(1,s-1.5);
    heights[j*columns+i]=level(x)+Math.min(-0.9+0.24*s*s*0.6+0.05*Math.sin(x*0.9+z)*Math.sin(z*1.3-x*0.31),4);
  }
  for(const r of rocks){
    const i0=Math.floor((r.x-r.r)/STEP),j0=Math.floor((r.z-r.r+WIDE/2)/STEP),n=Math.ceil(2*r.r/STEP)+1;
    for(let j=j0;j<=j0+n;j++)for(let i=i0;i<=i0+n;i++){
      const d=Math.hypot(i*STEP-r.x,j*STEP-WIDE/2-r.z)/r.r;
      if(d<1)heights[j*columns+i]=Math.max(heights[j*columns+i],level(r.x)-0.9+(r.h+0.35)*Math.sqrt(1-d*d));
    }
  }
  const stations:number[]=[];
  for(let x=2;x<LONG-2;x+=4)stations.push(x,level(x),middle(x)+WIDE/2,5,0.9,0.9,0,0,x<3?0.35:0.35);
  const basin={water:{size,sea:null,lakes:[],rivers:[{stations:new Float32Array(stations),lake:null,falls:new Uint32Array([])}]}} as never as {water:never};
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
  const gravel=surface('alluvium',0.135,0.12,0.101,733,0.018,0.23);
  const {data,geometry:field}=must(og.terrain.create(w,{columns,rows,size,heights,collision:true,layers:[gravel.layer]}));
  const ground=must(w.spawn({}));
  must(w.insert(ground,og.Collider,{shape:'heightfield',mesh:field}));
  must(w.insert(ground,og.Terrain,{data,exposeSoil:true}));
  river=must(w.spawn({}));
  must(w.insert(river,og.Water,{foamAmount:0.65,medium:'river'}));
  must(w.insert(river,og.River,{path:course(w,0),width:5.6,speed:0.9}));
  // Rafts by the lip and among the rocks: they float, drag on the river and go over.
  for(const x of [] as number[]){
    const raft=must(w.spawn({position:at(x,0.1,0.3)}));
    must(w.insert(raft,og.RigidBody,{}));
    must(w.insert(raft,og.Collider,{shape:'box',size:v(0.7,0.12,0.5),density:0.5}));
    must(w.insert(raft,og.Buoyancy,{waterDensity:1}));
    must(w.insert(raft,og.Mesh,{geometry:must(og.render.boxGeometry(w,{width:0.7,height:0.12,depth:0.5})),material:must(og.render.standardMaterial(w,{color:{r:0.3,g:0.18,b:0.08},roughness:0.8}))}));
  }
}
