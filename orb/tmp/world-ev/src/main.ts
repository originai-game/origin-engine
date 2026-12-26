import {og, type World, type SurfacePattern} from '@origingame/engine';
import {valley,views} from './valley.ts';

function must<T>(r:{ok:true;value:T}|{ok:false;reason:string}):T {
  if(!r.ok)throw Error(r.reason);
  return r.value;
}
const v=(x:number,y:number,z:number)=>({x,y,z});
const samples: [SurfacePattern,number,number,number,number][]=[
  ['sandstone',0.55,0.26,0.115,0.014],['granite',0.37,0.32,0.29,0.004],['marble',0.78,0.8,0.77,0.002],['wood',0.35,0.14,0.042,0.004],
  ['brick',0.49,0.12,0.052,0.022],['concrete',0.39,0.37,0.33,0.006],['asphalt',0.078,0.076,0.069,0.008],['metal',0.73,0.68,0.58,0.003],
  ['cloth',0.045,0.21,0.27,0.01],['leather',0.29,0.095,0.032,0.008],['snow',0.92,0.96,1,0.023],['ice',0.24,0.55,0.71,0.004],
];
function look(w:World,x:number,y:number,z:number){
  const position=v(x,y,z);
  Object.assign(must(w.resource(og.Camera)),{position,quaternion:og.transform.lookAt(position,v(x,y,0)),near:0.01,fov:36});
}
function lamp(w:World,x:number,y:number,z:number,intensity:number,distance:number,r=1,g=0.74,b=0.44){
  const e=must(w.spawn({position:v(x+120,y,z)}));
  must(w.insert(e,og.PointLight,{color:{r,g,b},intensity,distance,radius:0.05,castShadow:true}));
}
function eye(w:World,x:number,y:number,z:number,tx:number,ty:number,tz:number,fov:number){
  Object.assign(must(w.resource(og.Camera)),{position:v(x+120,y,z),quaternion:og.transform.lookAt(v(x+120,y,z),v(tx+120,ty,tz)),near:0.025,fov});
}
const night={
  sunk(w:World){lamp(w,-0.45,0.62,-3.3,3,6);lamp(w,0.15,0.22,1.3,1.5,5);},
  bank(w:World){lamp(w,-1.45,2.0,-3.5,5,8);lamp(w,0.95,1.2,1.3,5,8);},
  wet(w:World){eye(w,0.1,0.27,2.7,0.12,0.27,0.8,62);},
};
const evs:Record<string,(w:World)=>void>={
  inc0(w){must(w.resource(og.RenderSettings)).autoExposureIncident=0;},
  inc1(w){must(w.resource(og.RenderSettings)).autoExposureIncident=1;},
};
for(let k=-4;k<=48;k++)evs[`ev${k+4}`]=w=>{must(w.resource(og.RenderSettings)).autoExposure=false;must(w.resource(og.Camera)).exposure=2**(k/2);};
export default og.game({
  commands:{...views,...night,...evs,graphic(w){look(w,8,0,5.35);},detail(w){look(w,-1,0.52,2.22);}},
  start(w){
    must(og.render.applyQuality(w,'high'));
    Object.assign(must(w.resource(og.DayNight)),{enabled:true,start:20.6,speed:0,azimuth:55});
    const box=must(og.render.boxGeometry(w,{width:1,height:1,depth:0.09}));
    const back=must(og.render.boxGeometry(w,{width:6.6,height:4.3,depth:0.2}));
    const black=must(og.render.standardMaterial(w,{color:{r:0.019,g:0.022,b:0.025},roughness:0.72}));
    for(const offset of [0,8]){
      const base=must(w.spawn({position:v(offset,0,-0.18)}));
      must(w.insert(base,og.Mesh,{geometry:back,material:black,receiveShadow:true}));
      for(const [i,[pattern,r,g,b,relief]] of samples.entries()){
        const maps=must(og.procgen.surface({pattern,seed:5381,side:512,weathering:0.71,relief,size:{x:1,y:1},bands:offset?4:0,color:{r,g,b}}));
        const texture=(key:'albedo'|'normal'|'orm')=>must(og.load.imagePixels(w,`${pattern}/${offset}/${key}`,{width:maps.side,height:maps.side,kind:key==='albedo'?'color':'linear',rgba:maps[key]})).texture;
        const orm=texture('orm');
        const material=must(og.render.standardMaterial(w,{map:texture('albedo'),normalMap:texture('normal'),roughness:1,roughnessMap:orm,metalness:1,metalnessMap:orm,aoMap:orm}));
        const e=must(w.spawn({position:v(offset+((i%4)-1.5)*1.07,(1-Math.floor(i/4))*1.07,0)}));
        must(w.insert(e,og.Mesh,{geometry:box,material,castShadow:true,receiveShadow:true}));
      }
    }
    valley(w);
    look(w,0,0,5.35);
  },
});
