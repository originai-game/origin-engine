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
const ground=(x:number,z:number)=>{
  let h=-0.07*z+0.12*Math.sin(x*0.21+z*0.13)*Math.sin(z*0.27-x*0.11);
  for(const r of rocks){const d=Math.hypot(x-r.x,z-r.z)/r.r;if(d<1)h=Math.max(h,-0.07*r.z+r.r*r.h*(1.5*Math.sqrt(1-d*d)-0.5));}
  return h;
};
const BENCH:[string,ReturnType<typeof v>][]=[['shore',v(0,1,0)],['open',v(0,1,300)]];
let SEA:any;
// Down through a swell's surface and up again, over 7 s.
const sink=Object.fromEntries(Array.from({length:211},(_,k)=>[`s${k}`,(w:World)=>{
  const t=k/30,y=t<3.5?0.6-1.7*(t/3.5):-1.1+1.7*((t-3.5)/3.5);
  shot(w,v(0,y,40),v(0,y-0.05,20),62);
}]));
// The sea's film from `h` metres over the water, and down on to it over 3 s.
const over=(h:number)=>(w:World)=>{
  const r=og.physics.waterHeight(w,SEA,0,40),y=(r.ok?r.value:0)+h;
  shot(w,v(0,y,40),v(0,y-0.7,39),62);
};
const down=Object.fromEntries(Array.from({length:91},(_,k)=>[`g${k}`,over(3*(1-k/90)**1.6+0.04)]));
// Camera moves of 4 s at 30 a second: past the hull, past a pier under the bridge, along the crests, into the cave.
const move=(tag:string,a:number[],b:number[],c:number[],d:number[],fov:number)=>Object.fromEntries(Array.from({length:120},(_,k)=>[`${tag}${k}`,(w:World)=>{
  const t=k/119,m=(p:number[],q:number[])=>v(p[0]+(q[0]-p[0])*t,p[1]+(q[1]-p[1])*t,p[2]+(q[2]-p[2])*t);
  shot(w,m(a,b),m(c,d),fov);
}]));
export const views={
  ...sink,...down,
  ...move('mh',[-9,1.4,47.5],[7,1.2,47],[-3,0,43],[4,0,42.5],52),
  ...move('mp',[13,1.3,40],[27,1.2,33],[21,0,35],[36,0,33.5],55),
  ...move('mc',[6,0.8,72],[-6,0.7,60],[-12,0.2,48],[-22,0.2,40],50),
  ...move('mv',[-26,1.7,48],[-30,1.4,31],[-31,0.3,30],[-30,0.6,18],55),
  h30:over(0.3),h100:over(1),h300:over(3),
  shore(w:World){shot(w,v(-14,3.6,15),v(3,-0.6,-2),52);},
  night(w:World){Object.assign(must(w.resource(og.DayNight)),{start:23});},
  noon(w:World){Object.assign(must(w.resource(og.DayNight)),{start:9.5});},
  bridge(w:World){shot(w,v(15,1.25,32),v(40,0,32.5),58);},
  pier(w:World){shot(w,v(16.6,1.3,38.6),v(20.4,0,35.2),50);},
  cave(w:World){shot(w,v(-24,1.7,45),v(-30.5,0.4,30),55);},
  wall(w:World){shot(w,v(-10,1.6,27),v(3,-0.1,21.4),52);},
  hull(w:World){shot(w,v(-8,1.5,47.2),v(1,0,43.2),52);},
  crest(w:World){shot(w,v(0,0.75,70),v(-14,0.25,48),50);},
  corner(w:World){shot(w,v(-12,3,4),v(-24,1.2,-6),52);},
  inland(w:World){shot(w,v(0,3.6,-14),v(4,3,-40),52);},
  up(w:World){shot(w,v(0,5,-14),v(3,40,-20),50);},
  low(w:World){shot(w,v(-6,1.6,6),v(1,-0.3,-1),50);},
};
const FALL=0.9;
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
  const stone=must(og.render.standardMaterial(w,{color:{r:0.36,g:0.34,b:0.31},roughness:0.85}));
  const red=must(og.render.standardMaterial(w,{color:{r:0.32,g:0.05,b:0.03},roughness:0.45}));
  const box=(x:number,y:number,z:number,sx:number,sy:number,sz:number,material=stone)=>{
    const e=must(w.spawn({position:v(x,y,z)}));
    must(w.insert(e,og.Mesh,{geometry:must(og.render.boxGeometry(w,{width:sx,height:sy,depth:sz})),material,castShadow:true,receiveShadow:true}));
  };
  // A bridge on piers, its edge beams hanging low over the water.
  box(28,3.3,32,46,0.6,10);box(28,2.7,27.2,46,0.9,0.5);box(28,2.7,36.8,46,0.9,0.5);
  for(const x of [12,20,28,36,44])for(const z of [28.6,35.4])box(x,0,z,0.9,6.2,0.9);
  // A cave: two walls, a back and a roof.
  box(-36,1.5,26,3,9,16);box(-25,1.5,26,3,9,16);box(-30.5,1.5,17.5,14,9,2);box(-30.5,5,26,14,2.4,16);
  // A quay wall and a moored hull.
  box(0,1,20.4,26,7,1.6);
  box(0,0.45,42,9,2.3,3,red);
  const lamp=(x:number,y:number,z:number,intensity:number)=>{
    const e=must(w.spawn({position:v(x,y,z)}));
    must(w.insert(e,og.PointLight,{color:{r:1,g:0.62,b:0.3},intensity,distance:16,radius:0.12,castShadow:true}));
  };
  lamp(24,2.4,32,0.004);lamp(-3.5,2.4,44,0.004);lamp(-5,3,22.4,0.004);lamp(5,3,22.4,0.004);
}
