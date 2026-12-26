import {og,type World,type SurfacePattern} from '@origingame/engine';

function must<T>(r:{ok:true;value:T}|{ok:false;reason:string}):T {
  if(!r.ok)throw Error(r.reason);
  return r.value;
}
const v=(x:number,y:number,z:number)=>({x,y,z});
function shot(w:World,position:ReturnType<typeof v>,target:ReturnType<typeof v>,fov:number){
  Object.assign(must(w.resource(og.Camera)),{position,quaternion:og.transform.lookAt(position,target),near:0.025,fov});
}
// A river 4 m wide running straight at 30 degrees to the grid, rocks over 120..160 m of it.
const SIDE=224,STEP=0.25,TURN=30*Math.PI/180,C=Math.cos(TURN),S=Math.sin(TURN),LENGTH=236;
const level=(x:number)=>14-0.045*x;
const hash=(i:number)=>{const s=Math.sin(i*127.1+3.7)*43758.5453;return s-Math.floor(s);};
const rocks=Array.from({length:60},(_,i)=>{const k=i*4;return {x:120+40*hash(k),z:3.4*(hash(k+1)-0.5),r:0.3+0.4*hash(k+2),h:0.3+0.3*hash(k+3)};});
// Along and across the river, to the world's plane and back.
const world=(x:number,z:number)=>({x:(x-LENGTH/2)*C-z*S,z:(x-LENGTH/2)*S+z*C});
const at=(x:number,z:number,up:number)=>{const p=world(x,z);return v(p.x,level(x)+up,p.z);};
export const views={
  near(w:World){shot(w,at(133,0.8,1.5),at(140,0,-0.3),52);},
  above(w:World){shot(w,at(139,0.5,5),at(141,0,0),52);},
  far(w:World){shot(w,at(100,1,4),at(150,0,-1),40);},
  low(w:World){must(og.render.applyQuality(w,'low'));},
};
// The camera comes 80 m down the river, a frame at a time.
for(let i=0;i<200;i++)(views as never as Record<string,(w:World)=>void>)[`p${i}`]=w=>shot(w,at(46+0.4*i,1,3.5),at(150,0,0),34);
export function broad(w:World){
  const columns=SIDE/STEP+1,rows=columns,size={x:SIDE,y:SIDE};
  const heights=new Float32Array(columns*rows);
  for(let j=0;j<rows;j++)for(let i=0;i<columns;i++){
    const X=i*STEP-SIDE/2,Z=j*STEP-SIDE/2,x=X*C+Z*S+LENGTH/2,z=Z*C-X*S,s=Math.abs(z);
    const bank=(s-2)*0.55+0.12*Math.sin(x*0.9+z)*Math.sin(z*1.3-x*0.31)*Math.min(1,s-2);
    let h=level(x)+(s<2?-0.35*(1-(s/2)**4):Math.min(bank,5));
    if(s<3&&x>118&&x<162)for(const r of rocks){const d=Math.hypot(x-r.x,z-r.z)/r.r;if(d<1)h=Math.max(h,level(r.x)-0.35+(r.h+0.2)*Math.sqrt(1-d*d));}
    heights[j*columns+i]=h;
  }
  const stations:number[]=[];
  for(let x=14;x<=LENGTH-14;x+=4){const p=world(x,0);if(Math.max(Math.abs(p.x),Math.abs(p.z))<SIDE/2-3)stations.push(p.x+SIDE/2,level(x),p.z+SIDE/2,4,0.35,2.6,x>116&&x<164?0.7:0.2,0,3.4);}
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
  const {data,geometry:field}=must(og.terrain.create(w,{columns,rows,size,heights,water:basin.water,collision:true,layers:[gravel.layer]}));
  const ground=must(w.spawn({}));
  must(w.insert(ground,og.Collider,{shape:'heightfield',mesh:field}));
  must(w.insert(ground,og.Terrain,{data,exposeSoil:true}));
  const water=must(w.spawn({}));
  must(w.insert(water,og.Water,{foamAmount:0.65}));
  must(w.insert(water,og.TerrainWater,{terrain:ground,riverMedium:'river'}));
}
